/* lume_serial_link: see lume_serial_link.h, which also says where the one
 * source of this file is.
 *
 * On the wire, every packet is: "LSL1", type (1 byte), 0, count (2 bytes), body.
 * All numbers are little-endian.
 *
 *   HELLO  count = wire version; protocol (32), core version (32), queue (4)
 *   DATA   count bytes; index of the first (4), read (4), count * { tick (8),
 *          value, flags }
 *   ACK    read (4)
 *   GRANT  tick (8)
 *   PING   time (4), answered by PONG with the same time
 *
 * "read" is how many bytes of the session the core has taken from its queue: it
 * lets the other side send that much more. The host says HELLO to a console
 * that joins, the client answers with its own. Bytes pass after that. */

#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif

#include "lume_serial_link.h"

#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <time.h>
#include <unistd.h>

/* ---- libretro.h of RetroArch 1.22.2 ---- */

#define NP_SET_INTERFACE 78
#define NP_RELIABLE      (1 << 0)
#define NP_FLUSH_HINT    (1 << 2)

typedef void (*np_send_t)(int flags, const void *buf, size_t len, uint16_t client_id);
typedef void (*np_poll_receive_t)(void);

struct np_callback
{
   void (*start)(uint16_t client_id, np_send_t send_fn, np_poll_receive_t poll_receive_fn);
   void (*receive)(const void *buf, size_t len, uint16_t client_id);
   void (*stop)(void);
   void (*poll)(void);
   bool (*connected)(uint16_t client_id);
   void (*disconnected)(uint16_t client_id);
   const char *protocol_version;
};

/* ---- Wire ---- */

#define WIRE_VERSION 1

enum { MSG_HELLO = 1, MSG_DATA, MSG_ACK, MSG_GRANT, MSG_PING, MSG_PONG };

#define NAME_SIZE  (LSL_NAME_MAX + 1)
#define HEAD_SIZE  8
#define HELLO_SIZE (HEAD_SIZE + 2 * NAME_SIZE + 4)
#define DATA_HEAD  (HEAD_SIZE + 8)
#define ENTRY_SIZE 10
#define DATA_MAX   64 /* bytes of the port in one packet */

/* ---- Times ---- */

#define SECOND_US      1000000u
#define PING_US        SECOND_US
#define PING_SILENT_US (30 * SECOND_US) /* to a console long silent: its buffers must not fill */
#define SILENT_US      (10 * SECOND_US)
#define REPLACE_US     (3 * SECOND_US)  /* a console this silent gives its place to a new one */
#define ANSWER_US      (5 * SECOND_US)  /* told in the log when the handshake takes longer */
#define WAIT_STEP_NS   50000

/* Grants sent since the last packet of the other side. A console that stopped
 * must not fill the buffers of the frontend: above this only the newest grant is
 * kept, and goes when the other side speaks again. */
#define GRANTS_UNHEARD 1024

struct queue
{
   struct lsl_byte at[LSL_QUEUE];
   unsigned head, count;
};

static struct
{
   /* Names, kept across sessions */
   char tag[NAME_SIZE], protocol[NAME_SIZE], core[NAME_SIZE];
   char frontend_version[NAME_SIZE];

   /* link-want */
   bool want_on;
   unsigned want_off_frames;

   /* Session */
   bool session, host, has_peer;
   uint16_t peer;              /* client id of the other console */
   np_send_t send;
   np_poll_receive_t poll;
   enum lsl_status status;
   unsigned generation;
   bool hello_due;             /* our HELLO goes before anything else */
   bool in_poll;
   bool silence_told;
   uint64_t since_us;          /* the wait for the other console started */
   uint64_t heard_us;          /* its last packet */
   uint64_t ping_us, stats_us;

   /* Bytes */
   struct queue tx, rx;
   uint32_t tx_sent;           /* index of the next byte to leave */
   uint32_t tx_read;           /* how many the other core has read */
   uint32_t window;            /* how many it can hold */
   uint32_t rx_next;           /* index of the next byte to arrive */
   uint32_t rx_acked;          /* what we last told as read */

   /* Lockstep */
   uint64_t grant, peer_grant;
   bool grant_due;
   unsigned unheard;           /* grants sent since the last packet received */
   bool stalled;               /* a frame waited all it may, and no grant since */
   uint32_t waited_us;         /* in this frame */

   struct lsl_stats stats, told;
} s;

#if defined(__GNUC__)
__attribute__((format(printf, 1, 2)))
#endif
static void say(const char *fmt, ...)
{
   char line[384];
   va_list ap;
   va_start(ap, fmt);
   vsnprintf(line, sizeof(line), fmt, ap);
   va_end(ap);
   fprintf(stderr, "[%s] link: %s\n", s.tag, line);
}

static uint64_t now_us(void)
{
   struct timespec ts;
   clock_gettime(CLOCK_MONOTONIC, &ts);
   return (uint64_t)ts.tv_sec * SECOND_US + (uint64_t)ts.tv_nsec / 1000;
}

static void put16(uint8_t *p, uint16_t v)
{
   p[0] = (uint8_t)v;
   p[1] = (uint8_t)(v >> 8);
}

static void put32(uint8_t *p, uint32_t v)
{
   put16(p, (uint16_t)v);
   put16(p + 2, (uint16_t)(v >> 16));
}

static void put64(uint8_t *p, uint64_t v)
{
   put32(p, (uint32_t)v);
   put32(p + 4, (uint32_t)(v >> 32));
}

static uint16_t get16(const uint8_t *p)
{
   return (uint16_t)(p[0] | (p[1] << 8));
}

static uint32_t get32(const uint8_t *p)
{
   return get16(p) | ((uint32_t)get16(p + 2) << 16);
}

static uint64_t get64(const uint8_t *p)
{
   return get32(p) | ((uint64_t)get32(p + 4) << 32);
}

/* The rest of dst is zeroed: these buffers go on the wire. */
static void copy_name(char *dst, const char *src)
{
   size_t n = src ? strlen(src) : 0;
   if (n > LSL_NAME_MAX)
      n = LSL_NAME_MAX;
   memset(dst, 0, NAME_SIZE);
   if (n)
      memcpy(dst, src, n);
}

/* ---- Queues ---- */

static void push(struct queue *q, const struct lsl_byte *b)
{
   q->at[(q->head + q->count) % LSL_QUEUE] = *b;
   q->count++;
}

static void pop(struct queue *q)
{
   q->head = (q->head + 1) % LSL_QUEUE;
   q->count--;
}

static void clear(struct queue *q)
{
   q->head = q->count = 0;
}

/* Bytes of the session the core has taken, or that were dropped for it. */
static uint32_t rx_taken(void)
{
   return s.rx_next - s.rx.count;
}

/* ---- Status ---- */

static void wait_for_peer(void)
{
   s.status       = LSL_WAITING;
   s.since_us     = now_us();
   s.silence_told = false;
   s.hello_due    = false;
   s.grant_due    = false;
   clear(&s.tx);
}

static void go_up(void)
{
   clear(&s.tx);
   clear(&s.rx);
   s.tx_sent = s.tx_read = 0;
   s.rx_next = s.rx_acked = 0;
   s.grant   = s.peer_grant = 0;
   s.grant_due = s.stalled = false;
   s.unheard = 0;
   s.ping_us = 0;
   s.status  = LSL_UP;
   s.generation++;
}

static void end_session(void)
{
   if (!s.session)
      return;
   say("session ended, %lu bytes sent, %lu received, %lu dropped",
       (unsigned long)s.stats.sent, (unsigned long)s.stats.received,
       (unsigned long)s.stats.dropped);
   s.session = s.host = s.has_peer = false;
   s.hello_due = s.grant_due = false;
   s.send   = NULL;
   s.poll   = NULL;
   s.status = LSL_OFF;
   clear(&s.tx);
   memset(&s.stats, 0, sizeof(s.stats));
}

/* ---- Sending ----
 *
 * The frontend may find the connection dead inside a send and call
 * np_disconnected or np_stop from there: everything is checked again after
 * each packet. */

static void send_packet(uint8_t *pkt, uint8_t type, uint16_t count, size_t len)
{
   if (!s.send || !s.has_peer)
      return;
   memcpy(pkt, "LSL1", 4);
   pkt[4] = type;
   pkt[5] = 0;
   put16(pkt + 6, count);
   s.send(NP_RELIABLE | NP_FLUSH_HINT, pkt, len, s.peer);
}

static void send_hello(void)
{
   uint8_t pkt[HELLO_SIZE];
   s.hello_due = false;
   memcpy(pkt + HEAD_SIZE, s.protocol, NAME_SIZE);
   memcpy(pkt + HEAD_SIZE + NAME_SIZE, s.core, NAME_SIZE);
   put32(pkt + HEAD_SIZE + 2 * NAME_SIZE, LSL_QUEUE);
   send_packet(pkt, MSG_HELLO, WIRE_VERSION, sizeof(pkt));
}

static void send_time(uint8_t type, uint32_t time)
{
   uint8_t pkt[HEAD_SIZE + 4];
   put32(pkt + HEAD_SIZE, time);
   send_packet(pkt, type, 0, sizeof(pkt));
}

/* Bytes that fit in what the other side can still hold. */
static uint32_t may_send(void)
{
   uint32_t flying = s.tx_sent - s.tx_read;
   uint32_t room   = flying < s.window ? s.window - flying : 0;
   return room < s.tx.count ? room : s.tx.count;
}

static void send_data(void)
{
   uint8_t pkt[DATA_HEAD + DATA_MAX * ENTRY_SIZE];
   uint32_t i, n = may_send();
   if (n > DATA_MAX)
      n = DATA_MAX;
   put32(pkt + HEAD_SIZE, s.tx_sent);
   s.rx_acked = rx_taken();
   put32(pkt + HEAD_SIZE + 4, s.rx_acked);
   for (i = 0; i < n; i++)
   {
      const struct lsl_byte *b = &s.tx.at[s.tx.head];
      uint8_t *e = pkt + DATA_HEAD + i * ENTRY_SIZE;
      put64(e, b->tick);
      e[8] = b->value;
      e[9] = b->flags;
      pop(&s.tx);
   }
   s.tx_sent    += n;
   s.stats.sent += n;
   send_packet(pkt, MSG_DATA, (uint16_t)n, DATA_HEAD + n * ENTRY_SIZE);
}

/* ack_all: also tell a small number of bytes read, once a frame. */
static void flush(bool ack_all)
{
   uint32_t unacked;
   if (s.hello_due)
      send_hello();
   while (s.status == LSL_UP && may_send())
      send_data();
   if (s.status != LSL_UP)
      return;
   unacked = rx_taken() - s.rx_acked;
   if (unacked >= LSL_QUEUE / 4 || (ack_all && unacked))
   {
      uint8_t pkt[HEAD_SIZE + 4];
      s.rx_acked = rx_taken();
      put32(pkt + HEAD_SIZE, s.rx_acked);
      send_packet(pkt, MSG_ACK, 0, sizeof(pkt));
   }
   if (s.status == LSL_UP && s.grant_due && !s.tx.count && s.unheard < GRANTS_UNHEARD)
   {
      uint8_t pkt[HEAD_SIZE + 8];
      s.grant_due = false;
      s.unheard++;
      put64(pkt + HEAD_SIZE, s.grant);
      send_packet(pkt, MSG_GRANT, 0, sizeof(pkt));
   }
}

/* ---- Receiving ---- */

static void got_hello(const uint8_t *pkt)
{
   char protocol[NAME_SIZE], core[NAME_SIZE];
   const unsigned wire = get16(pkt + 6);

   memcpy(protocol, pkt + HEAD_SIZE, NAME_SIZE);
   memcpy(core, pkt + HEAD_SIZE + NAME_SIZE, NAME_SIZE);
   protocol[LSL_NAME_MAX] = core[LSL_NAME_MAX] = 0;

   /* The answer goes also to a console we refuse: it has to know why. */
   if (!s.host)
      s.hello_due = true;

   if (wire != WIRE_VERSION || strcmp(protocol, s.protocol) || strcmp(core, s.core))
   {
      clear(&s.tx);
      s.status = LSL_REFUSED;
      say("refused: the other console has %s, core %s, wire %u; this one has %s, core %s, wire %u",
          protocol, core, wire, s.protocol, s.core, (unsigned)WIRE_VERSION);
      return;
   }
   s.window = get32(pkt + HEAD_SIZE + 2 * NAME_SIZE);
   if (s.window > LSL_QUEUE)
      s.window = LSL_QUEUE;
   go_up();
   say("cable up, %s, core %s", s.protocol, s.core);
}

/* What the other core has read. Never more than what we sent. */
static void got_read(uint32_t read)
{
   if (read - s.tx_read <= s.tx_sent - s.tx_read)
      s.tx_read = read;
   else
      s.stats.bad++;
}

static void got_data(const uint8_t *pkt, unsigned count)
{
   unsigned i;
   const uint32_t first = get32(pkt + HEAD_SIZE);

   /* A reliable transport never does this; the count must stay right anyway,
    * or the other side would stop sending. */
   if (first != s.rx_next || count > LSL_QUEUE - s.rx.count)
   {
      s.stats.bad++;
      say("packet out of order or too big: byte %lu, expected %lu, %u bytes",
          (unsigned long)first, (unsigned long)s.rx_next, count);
      if (count > LSL_QUEUE - s.rx.count)
         count = LSL_QUEUE - s.rx.count;
   }
   got_read(get32(pkt + HEAD_SIZE + 4));
   for (i = 0; i < count; i++)
   {
      const uint8_t *e = pkt + DATA_HEAD + i * ENTRY_SIZE;
      struct lsl_byte b;
      b.tick  = get64(e);
      b.value = e[8];
      b.flags = e[9];
      push(&s.rx, &b);
   }
   s.rx_next         = first + count;
   s.stats.received += count;
}

static bool well_formed(const uint8_t *pkt, size_t len)
{
   if (len < HEAD_SIZE || memcmp(pkt, "LSL1", 4))
      return false;
   switch (pkt[4])
   {
      case MSG_HELLO:
         return len == HELLO_SIZE;
      case MSG_DATA:
         return get16(pkt + 6) <= DATA_MAX
             && len == DATA_HEAD + (size_t)get16(pkt + 6) * ENTRY_SIZE;
      case MSG_GRANT:
         return len == HEAD_SIZE + 8;
      case MSG_ACK:
      case MSG_PING:
      case MSG_PONG:
         return len == HEAD_SIZE + 4;
   }
   return false;
}

static void np_receive(const void *buf, size_t len, uint16_t client_id)
{
   const uint8_t *pkt = (const uint8_t*)buf;

   if (!s.session)
      return;
   if (!s.has_peer || client_id != s.peer || !well_formed(pkt, len))
   {
      if (!s.stats.bad++)
         say("ignored a packet of %lu bytes from player %u",
             (unsigned long)len, (unsigned)client_id + 1);
      return;
   }
   s.heard_us = now_us();
   s.unheard  = 0;

   if (pkt[4] == MSG_HELLO)
   {
      /* The host speaks first: a HELLO before ours went is an answer to an
       * earlier one. */
      if (!s.host || !s.hello_due)
         got_hello(pkt);
      return;
   }
   if (s.status != LSL_UP)
      return;
   switch (pkt[4])
   {
      case MSG_DATA:
         got_data(pkt, get16(pkt + 6));
         break;
      case MSG_ACK:
         got_read(get32(pkt + HEAD_SIZE));
         break;
      case MSG_GRANT:
         if (get64(pkt + HEAD_SIZE) > s.peer_grant)
         {
            s.peer_grant = get64(pkt + HEAD_SIZE);
            s.stalled    = false;
         }
         break;
      case MSG_PING:
         if (!s.hello_due)
            send_time(MSG_PONG, get32(pkt + HEAD_SIZE));
         break;
      case MSG_PONG:
         s.stats.rtt_us = (uint32_t)s.heard_us - get32(pkt + HEAD_SIZE);
         if (s.stats.rtt_us > s.stats.rtt_max_us)
            s.stats.rtt_max_us = s.stats.rtt_us;
         break;
   }
}

/* ---- Session ---- */

static void np_start(uint16_t client_id, np_send_t send_fn, np_poll_receive_t poll_receive_fn)
{
   end_session();
   memset(&s.stats, 0, sizeof(s.stats));
   memset(&s.told, 0, sizeof(s.told));
   clear(&s.rx);
   s.session  = true;
   s.host     = client_id == 0;
   s.has_peer = !s.host;       /* a client is joined to the host already */
   s.peer     = 0;
   s.send     = send_fn;
   s.poll     = poll_receive_fn;
   s.stats_us = s.heard_us = now_us();
   wait_for_peer();
   say("session started as player %u", (unsigned)client_id + 1);
}

static void np_stop(void)
{
   end_session();
}

/* Host: a console joins. The cable has two ends. */
static bool np_connected(uint16_t client_id)
{
   if (!s.session || !s.host)
      return false;
   if (s.has_peer && client_id != s.peer)
   {
      if (now_us() - s.heard_us < REPLACE_US)
      {
         say("player %u refused: the cable has two ends", (unsigned)client_id + 1);
         return false;
      }
      say("player %u is silent, player %u takes its place",
          (unsigned)s.peer + 1, (unsigned)client_id + 1);
   }
   wait_for_peer();
   s.has_peer  = true;
   s.peer      = client_id;
   s.heard_us  = s.since_us;
   s.hello_due = true;         /* sent by lsl_frame: the client is told it plays first */
   say("player %u joined", (unsigned)client_id + 1);
   return true;
}

static void np_disconnected(uint16_t client_id)
{
   if (!s.session || !s.has_peer || client_id != s.peer)
      return;
   s.has_peer = false;
   wait_for_peer();
   say("player %u left", (unsigned)client_id + 1);
}

bool lsl_init(lsl_environment_t environ_cb, const struct lsl_config *config)
{
   static struct np_callback cb;
   char version[2 * NAME_SIZE];

   copy_name(s.tag, config->tag);
   copy_name(s.protocol, config->protocol);
   copy_name(s.core, config->core_version);
   /* The frontend only warns about a difference; the HELLO refuses it. */
   snprintf(version, sizeof(version), "%s %s", s.protocol, s.core);
   copy_name(s.frontend_version, version);

   cb.start            = np_start;
   cb.receive          = np_receive;
   cb.stop             = np_stop;
   cb.connected        = np_connected;
   cb.disconnected     = np_disconnected;
   cb.protocol_version = s.frontend_version;
   if (environ_cb(NP_SET_INTERFACE, &cb))
      return true;
   say("the frontend has no netpacket interface, or it was set too late");
   return false;
}

/* ---- link-want ----
 *
 * The contract of gpsp and gambatte (docs/LUME-LINK.md): while the game wants
 * the cable, $XDG_RUNTIME_DIR/lume/link-want (/run/user/<uid>/lume without it)
 * holds the pid of this process and an end of line. One file operation per
 * change. */

static void want_set(bool on)
{
   char dir[256], path[288];
   const char *xdg = getenv("XDG_RUNTIME_DIR");

   if (xdg && *xdg)
      snprintf(dir, sizeof(dir), "%s/lume", xdg);
   else
      snprintf(dir, sizeof(dir), "/run/user/%u/lume", (unsigned)getuid());
   snprintf(path, sizeof(path), "%s/link-want", dir);

   s.want_on         = on;
   s.want_off_frames = 0;
   if (on)
   {
      FILE *f;
      mkdir(dir, 0700); /* usually there already */
      f = fopen(path, "w");
      if (f)
      {
         fprintf(f, "%d\n", (int)getpid());
         fclose(f);
         say("the game wants the cable, wrote %s", path);
      }
      else
         say("the game wants the cable, cannot write %s", path);
   }
   else
   {
      unlink(path);
      say("the game no longer wants the cable, removed %s", path);
   }
}

static void want_frame(bool wants)
{
   if (wants)
   {
      s.want_off_frames = 0;
      if (!s.want_on)
         want_set(true);
   }
   else if (s.want_on && ++s.want_off_frames >= LSL_WANT_OFF_FRAMES)
      want_set(false);
}

/* ---- Once a frame ---- */

static void tell_stats(void)
{
   const struct lsl_stats *a = &s.stats, *b = &s.told;
   if (a->sent != b->sent || a->received != b->received || a->dropped != b->dropped
         || a->timeouts != b->timeouts)
      say("%lu bytes sent, %lu received, %lu dropped, %lu waits timed out, "
          "waiting %u to send %u to read, round trip %lu us max %lu us",
          (unsigned long)(a->sent - b->sent), (unsigned long)(a->received - b->received),
          (unsigned long)(a->dropped - b->dropped), (unsigned long)(a->timeouts - b->timeouts),
          s.tx.count, s.rx.count, (unsigned long)a->rtt_us, (unsigned long)a->rtt_max_us);
   s.told = s.stats;
}

static void session_frame(void)
{
   const uint64_t now = now_us();

   s.waited_us = 0;
   flush(true);

   if (s.status == LSL_UP)
   {
      const uint32_t every = now - s.heard_us > SILENT_US ? PING_SILENT_US : PING_US;
      if (now - s.ping_us >= every)
      {
         s.ping_us = now;
         send_time(MSG_PING, (uint32_t)now);
      }
   }
   else if (s.status == LSL_WAITING && s.has_peer && !s.silence_told
         && now - s.since_us > ANSWER_US)
   {
      s.silence_told = true;
      say("the other console does not answer");
   }
   if (s.session && now - s.stats_us >= SECOND_US)
   {
      s.stats_us = now;
      tell_stats();
   }
}

void lsl_frame(bool wants_cable)
{
   if (!wants_cable && !s.want_on && !s.session)
      return;
   want_frame(wants_cable);
   if (s.session)
      session_frame();
}

void lsl_close(void)
{
   if (s.want_on)
      want_set(false);
   end_session();
   clear(&s.rx);
}

/* ---- State ---- */

enum lsl_status lsl_status(void)
{
   return s.status;
}

bool lsl_is_host(void)
{
   return s.host;
}

unsigned lsl_generation(void)
{
   return s.generation;
}

void lsl_get_stats(struct lsl_stats *out)
{
   *out = s.stats;
}

/* ---- Bytes ---- */

bool lsl_write(uint64_t tick, uint8_t value, uint8_t flags)
{
   struct lsl_byte b;
   if (s.status != LSL_UP)
      return false;
   if (s.tx.count == LSL_QUEUE)
   {
      s.stats.dropped++;
      return false;
   }
   b.tick  = tick;
   b.value = value;
   b.flags = flags;
   push(&s.tx, &b);
   return true;
}

unsigned lsl_tx_free(void)
{
   return s.status == LSL_UP ? LSL_QUEUE - s.tx.count : 0;
}

bool lsl_peek(struct lsl_byte *out)
{
   if (!s.rx.count)
      return false;
   if (out)
      *out = s.rx.at[s.rx.head];
   return true;
}

bool lsl_read(struct lsl_byte *out)
{
   if (!lsl_peek(out))
      return false;
   pop(&s.rx);
   return true;
}

unsigned lsl_rx_count(void)
{
   return s.rx.count;
}

void lsl_rx_clear(void)
{
   clear(&s.rx);
}

void lsl_flush(void)
{
   if (s.session)
      flush(false);
}

void lsl_poll(void)
{
   if (!s.poll || s.in_poll)
      return;
   s.in_poll = true;
   s.poll();
   s.in_poll = false;
}

/* ---- Lockstep ---- */

void lsl_grant(uint64_t tick)
{
   if (s.status != LSL_UP)
      return;
   if (tick > s.grant)
   {
      s.grant     = tick;
      s.grant_due = true;
   }
   flush(false);
}

uint64_t lsl_peer_grant(void)
{
   return s.peer_grant;
}

bool lsl_wait_grant(uint64_t tick, unsigned max_us)
{
   const struct timespec step = { 0, WAIT_STEP_NS };
   const unsigned generation  = s.generation;
   uint64_t start;
   uint32_t left, waited = 0;

   if (s.status != LSL_UP)
      return false;
   if (s.peer_grant >= tick)
      return true;
   flush(false);
   lsl_poll();

   left  = s.waited_us < LSL_WAIT_MAX_US ? LSL_WAIT_MAX_US - s.waited_us : 0;
   if (max_us > left)
      max_us = left;
   start = now_us();
   while (s.status == LSL_UP && s.generation == generation
         && s.peer_grant < tick && !s.stalled && waited < max_us)
   {
      nanosleep(&step, NULL);
      if (s.tx.count || s.grant_due) /* held for the other side: it may wait for them */
         flush(false);
      lsl_poll();
      waited = (uint32_t)(now_us() - start);
   }
   s.waited_us += waited;
   if (s.status != LSL_UP || s.generation != generation)
      return false;
   if (s.peer_grant >= tick)
      return true;
   if (max_us)
      s.stats.timeouts++;
   if (s.waited_us >= LSL_WAIT_MAX_US)
      s.stalled = true;
   return false;
}
