/* lume_serial_link: the link cable of an emulated serial port, over the
 * netpacket interface of the frontend (Lume Retro OS, neogeo-pocket-core D4).
 *
 * Moves the bytes of a serial port between two consoles, in order, both ways.
 * The core keeps the whole emulation of its port; this module only carries the
 * bytes, joins and drops the other console, refuses one that runs something
 * else, and tells the system when the game wants a cable (link-want).
 *
 * ONE SOURCE, MANY COPIES. The source is aports/_lume_shared/serial-link/ of
 * the Lume repository. A core carries lume_serial_link.h and .c in its patch
 * byte for byte (tests/unit/test_serial_link.py compares them): change the
 * source, never a copy. What is particular to a core goes in the core's files.
 *
 * It does not include libretro.h, on purpose: some cores carry an old one where
 * SET_NETPACKET_INTERFACE is 76, a removed call with other signatures. The
 * module has the definitions of RetroArch 1.22.2 (call 78) inside. A core MUST
 * NOT set the netpacket interface itself.
 *
 * HOW A CORE USES IT
 *
 *   retro_load_game      lsl_init(environ_cb, &config);
 *   port, byte sent      lsl_write(tick, value, flags);
 *   port, byte wanted    lsl_peek(&b) / lsl_read(&b), at the pace of the port
 *   retro_run, its end   lsl_frame(the game has its serial port in use);
 *   retro_unserialize    if (lsl_status() != LSL_OFF) return false;
 *   retro_unload_game    lsl_close();
 *   retro_deinit         lsl_close();
 *
 * THREADS. None of this is thread safe. Every call comes from the thread that
 * runs retro_run, inside a libretro entry point. The frontend's own callbacks
 * come in the same thread, between two retro_run or inside lsl_poll, lsl_flush,
 * lsl_frame and lsl_wait_grant: after any of these four, the status may have
 * changed and bytes may have arrived. No other function changes the status,
 * except lsl_close.
 *
 * TIME. Nothing here waits, except lsl_wait_grant, which has a limit. A byte
 * written leaves the console at the next lsl_flush or lsl_frame. A byte from
 * the other side can be read after the frontend polled the network: before each
 * retro_run, or at lsl_poll. So with lsl_frame alone a byte takes up to about
 * one frame, plus the cable, plus the wait for the other console's next frame.
 *
 * THE OTHER SIDE STOPPED (menu open, slow frame). Its bytes wait in order. What
 * is on its way to it is limited to LSL_QUEUE bytes, because the frontend's
 * send blocks for ever once its buffers are full. Beyond that, bytes wait in
 * the send queue, and beyond that lsl_write refuses them.
 *
 * NO SESSION. lsl_frame costs one test, and every read finds an empty queue.
 *
 * SAVE STATES. Nothing here belongs in a save state. */

#ifndef LUME_SERIAL_LINK_H
#define LUME_SERIAL_LINK_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Bytes each queue holds, sending and receiving. Over 0.5 s of the port at
 * 19200 baud, and over 0.25 s at 38400. */
#define LSL_QUEUE 1024

/* The most lsl_wait_grant waits within one frame, all its calls together. */
#define LSL_WAIT_MAX_US 50000

/* Frames out of the port before link-want is removed (about 3 s). */
#define LSL_WANT_OFF_FRAMES 180

/* Longest protocol and core_version, in characters. */
#define LSL_NAME_MAX 31

enum lsl_status
{
   LSL_OFF = 0, /* no session: the console is alone */
   LSL_WAITING, /* session open, the other console is not here (yet, or any more) */
   LSL_REFUSED, /* the other console runs something else: no byte passes */
   LSL_UP       /* the cable joins two consoles */
};

struct lsl_config
{
   /* Name of the core in the log lines: "[tag] link: ..." on stderr, which the
    * frontend's log keeps at any log level. */
   const char *tag;
   /* What the bytes and flags mean, with a version: "ngp-sio/1". Change it when
    * the core's use of tick or flags changes. */
   const char *protocol;
   /* Version of the core. Must be the same text on ARM and ARM64 for the same
    * source. Both this and protocol must be equal on the two consoles. */
   const char *core_version;
};

/* One byte of the port. The module carries tick and flags and never looks at
 * them: a core that does not need them passes 0. */
struct lsl_byte
{
   uint64_t tick;  /* emulated time on the SENDER's clock (see lsl_generation) */
   uint8_t  value;
   uint8_t  flags; /* free for the core: baud rate, a control line, ... */
};

struct lsl_stats
{
   uint32_t sent;       /* bytes that left for the other console */
   uint32_t received;   /* bytes that arrived */
   uint32_t dropped;    /* bytes lsl_write refused because the queue was full */
   uint32_t bad;        /* packets ignored: malformed, or not from the peer */
   uint32_t timeouts;   /* lsl_wait_grant calls that ended without the grant */
   uint32_t rtt_us;     /* latest round trip, frame waits of both included */
   uint32_t rtt_max_us;
};

/* The signature of retro_environment_t. */
typedef bool (*lsl_environment_t)(unsigned cmd, void *data);

/* ---- Life ---- */

/* Offers the netpacket interface to the frontend and keeps the names (copied).
 * Call it in retro_load_game, on every load: the frontend forgets the interface
 * when it unloads a core, and refuses it once a session runs. Calling it again
 * is harmless and does not disturb a session. False when the frontend has no
 * such interface: everything else still works, without a session ever. */
bool lsl_init(lsl_environment_t environ_cb, const struct lsl_config *config);

/* The game goes away: removes link-want, ends the session on this side and
 * empties the queues. Call it in retro_unload_game and in retro_deinit; a
 * second call does nothing. */
void lsl_close(void);

/* Once per retro_run, at its end, always (session or not). wants_cable: the
 * game has its serial port in use in this frame, in the core's best reading of
 * it. Does the once-a-frame work: link-want, the handshake, lsl_flush, the
 * keepalive, the log. Never waits. */
void lsl_frame(bool wants_cable);

/* ---- State ---- */

enum lsl_status lsl_status(void);

/* Whether this console opened the session. For a port where the two ends
 * differ; false without a session. */
bool lsl_is_host(void);

/* Changes every time the status becomes LSL_UP, also when it goes from LSL_UP
 * to LSL_UP because the other console came back. Both queues and the grants
 * were just emptied. A core that uses ticks takes this as zero of its clock:
 * tick = own emulated time - own time when the generation changed. The two
 * zeros are about half a round trip and one frame apart. */
unsigned lsl_generation(void);

/* Counters since the session started; all 0 without one. */
void lsl_get_stats(struct lsl_stats *out);

/* ---- Bytes ---- */

/* Sends one byte. True: it will arrive, in order, unless the cable goes. False:
 * the byte is gone, as on a wire: nobody at the other end, or the queue is full
 * (the NEW byte is dropped, those waiting are kept, counted in dropped). Never
 * waits: it only queues, see lsl_flush. */
bool lsl_write(uint64_t tick, uint8_t value, uint8_t flags);

/* Bytes lsl_write accepts now; 0 unless LSL_UP. A core can show a full queue to
 * the game as a send buffer that is still busy. */
unsigned lsl_tx_free(void);

/* The oldest received byte. False when there is none. Reading takes it off the
 * queue, peeking does not. out may be NULL. Bytes received before the cable
 * went can still be read; they are dropped when a console joins.
 *
 * Whoever does not read stops the other side, after LSL_QUEUE bytes. A port
 * that is off loses bytes on the hardware, so a core with its port off must
 * still read (at the port's pace) or call lsl_rx_clear. */
bool lsl_peek(struct lsl_byte *out);
bool lsl_read(struct lsl_byte *out);

/* Bytes waiting to be read. */
unsigned lsl_rx_count(void);

/* Drops every received byte: console reset, port switched off. */
void lsl_rx_clear(void);

/* Sends what is queued now, instead of at lsl_frame. One packet for up to 64
 * bytes: worth a call per burst, not one per byte. */
void lsl_flush(void);

/* Takes what arrived now, instead of before the next retro_run. It is a system
 * call or more: a few times per frame, not once per scanline. */
void lsl_poll(void);

/* ---- Lockstep (optional) ----
 *
 * For a core that keeps the two consoles together in emulated time. A core that
 * does not use this section pays nothing and sends nothing for it.
 *
 * A grant for tick T is a promise: "every byte I send from now on has
 * tick >= T". Packets keep their order, so when T is seen, every byte before T
 * is in the queue already, and the receiver may run up to T. */

/* Promises. Sends the queued bytes, then the grant (after them, always, also
 * when they have to wait). A tick not above the last one promised is ignored. */
void lsl_grant(uint64_t tick);

/* The newest promise of the other console in this generation; 0 before one. */
uint64_t lsl_peer_grant(void);

/* Waits until lsl_peer_grant() >= tick, max_us at most, 0 to only look (it still
 * sends and polls). True when it holds. False when the time ran out or the
 * cable went: the core MUST then go on without it, the game never stops for the
 * other console.
 *
 * All the waits of one frame add up to LSL_WAIT_MAX_US at most. Once a frame
 * used all of it, waits return at once until the other console promises again:
 * a console in its menu costs one slow frame, not all of them. */
bool lsl_wait_grant(uint64_t tick, unsigned max_us);

#ifdef __cplusplus
}
#endif

#endif
