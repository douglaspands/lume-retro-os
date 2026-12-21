/* PC test bench for the Lume link of parallel_n64 (lume-link, group 12).
 *
 * One host and N clients, each a process with its own copy of the core,
 * joined by socket pairs that stand in for RetroArch's netpacket transport
 * (send, poll_receive, connected). Each process presses its own scripted
 * pads; the core writes a per-frame hash of the machine (LUME_N64_LINK_TRACE)
 * and the traces are compared afterwards.
 *
 * usage: n64link_harness <core.so> <rom> <outdir> <frames> <join frames...>
 *        [-o key=value]...
 * Each join frame adds a client that joins at that frame of its own run;
 * a client fills its save memory with other bytes than the host's first. */

#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

#include "libretro.h"

#define MAX_CLIENTS 3

static struct {
   void (*init)(void);
   void (*deinit)(void);
   void (*set_environment)(retro_environment_t);
   void (*set_video_refresh)(retro_video_refresh_t);
   void (*set_audio_sample)(retro_audio_sample_t);
   void (*set_audio_sample_batch)(retro_audio_sample_batch_t);
   void (*set_input_poll)(retro_input_poll_t);
   void (*set_input_state)(retro_input_state_t);
   void (*set_controller_port_device)(unsigned, unsigned);
   bool (*load_game)(const struct retro_game_info*);
   void (*run)(void);
   void *(*get_memory_data)(unsigned);
   size_t (*get_memory_size)(unsigned);
} core;

static const char *opt_keys[64];
static const char *opt_vals[64];
static int n_opts;

static int me;                 /* 0 host, k client */
static int fds[MAX_CLIENTS + 1];   /* host: fds[k] to client k; client: fds[0] */
static bool joined[MAX_CLIENTS + 1];   /* host: client k connected (RetroArch's PLAYING) */
static int n_clients;
static bool started;
static char sysdir[512];
static unsigned local_frame;
static struct retro_netpacket_callback np;
static bool have_np;

/* ---- transport: [u32 len][u8 kind][u16 id][payload] ---- */

static void write_all(int fd, const void *buf, size_t len)
{
   const uint8_t *p = buf;
   while (len)
   {
      ssize_t n = write(fd, p, len);
      if (n < 0)
      {
         if (errno == EINTR)
            continue;
         if (errno == EAGAIN)
         {
            struct pollfd pf = { fd, POLLOUT, 0 };
            poll(&pf, 1, 100);
            continue;
         }
         return;
      }
      p += n;
      len -= n;
   }
}

static void send_frame(int fd, uint8_t kind, uint16_t id, const void *buf, size_t len)
{
   uint8_t hdr[7];
   uint32_t l = (uint32_t)len;
   memcpy(hdr, &l, 4);
   hdr[4] = kind;
   memcpy(hdr + 5, &id, 2);
   write_all(fd, hdr, 7);
   if (len)
      write_all(fd, buf, len);
}

static uint8_t rxbuf[MAX_CLIENTS + 1][1 << 20];
static size_t rxlen[MAX_CLIENTS + 1];

static void pump(int slot)
{
   int fd = fds[slot];
   for (;;)
   {
      ssize_t n;
      size_t off = 0;
      if (fd < 0)
         return;
      n = read(fd, rxbuf[slot] + rxlen[slot], sizeof(rxbuf[slot]) - rxlen[slot]);
      if (n <= 0)
      {
         if (n == 0 && me == 0 && started)
         {
            np.disconnected((uint16_t)slot);
            close(fd);
            fds[slot] = -1;
         }
         return;
      }
      rxlen[slot] += n;
      while (rxlen[slot] - off >= 7)
      {
         uint32_t l;
         uint16_t id;
         uint8_t kind;
         memcpy(&l, rxbuf[slot] + off, 4);
         kind = rxbuf[slot][off + 4];
         memcpy(&id, rxbuf[slot] + off + 5, 2);
         if (rxlen[slot] - off < 7 + l)
            break;
         if (kind == 1)
         {
            joined[slot] = true;
            if (me == 0 && started && np.connected)
               np.connected((uint16_t)slot);
         }
         else if (started)
            np.receive(rxbuf[slot] + off + 7, l, me == 0 ? (uint16_t)slot : 0);
         off += 7 + l;
      }
      memmove(rxbuf[slot], rxbuf[slot] + off, rxlen[slot] - off);
      rxlen[slot] -= off;
   }
}

static void RETRO_CALLCONV np_send(int flags, const void *buf, size_t len, uint16_t client_id)
{
   (void)flags;
   if (!buf || !len)
      return;
   if (me)
   {
      send_frame(fds[0], 0, me, buf, len);
      return;
   }
   if (client_id == RETRO_NETPACKET_BROADCAST)
   {
      int k;
      /* like RetroArch, only to the clients connected and playing */
      for (k = 1; k <= n_clients; k++)
         if (fds[k] >= 0 && joined[k])
            send_frame(fds[k], 0, 0, buf, len);
   }
   else if (client_id >= 1 && client_id <= n_clients && fds[client_id] >= 0 && joined[client_id])
      send_frame(fds[client_id], 0, 0, buf, len);
}

static void RETRO_CALLCONV np_poll_receive(void)
{
   if (me)
      pump(0);
   else
   {
      int k;
      for (k = 1; k <= n_clients; k++)
         pump(k);
   }
}

/* ---- frontend callbacks ---- */

static void RETRO_CALLCONV log_cb(enum retro_log_level level, const char *fmt, ...)
{
   va_list ap;
   if (level < RETRO_LOG_WARN)
      return;
   va_start(ap, fmt);
   fprintf(stderr, "[core %d] ", me);
   vfprintf(stderr, fmt, ap);
   va_end(ap);
}

static bool RETRO_CALLCONV env_cb(unsigned cmd, void *data)
{
   switch (cmd & 0xFFFF)
   {
      case RETRO_ENVIRONMENT_GET_VARIABLE:
      {
         struct retro_variable *v = data;
         int i;
         v->value = NULL;
         for (i = 0; i < n_opts; i++)
            if (!strcmp(v->key, opt_keys[i]))
            {
               v->value = opt_vals[i];
               return true;
            }
         return false;
      }
      case RETRO_ENVIRONMENT_SET_NETPACKET_INTERFACE:
         np = *(const struct retro_netpacket_callback*)data;
         have_np = true;
         return true;
      case RETRO_ENVIRONMENT_GET_LOG_INTERFACE:
         ((struct retro_log_callback*)data)->log = log_cb;
         return true;
      case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
      case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
         *(const char**)data = sysdir;
         return true;
      case RETRO_ENVIRONMENT_GET_CAN_DUPE:
         *(bool*)data = true;
         return true;
      case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
         return true;
      case RETRO_ENVIRONMENT_GET_AUDIO_VIDEO_ENABLE:
         *(int*)data = 3;
         return true;
      default:
         return false;
   }
}

static void RETRO_CALLCONV video_cb(const void *d, unsigned w, unsigned h, size_t p)
{ (void)d; (void)w; (void)h; (void)p; }
static void RETRO_CALLCONV audio_cb(int16_t l, int16_t r) { (void)l; (void)r; }
static size_t RETRO_CALLCONV audio_batch_cb(const int16_t *d, size_t f) { (void)d; return f; }
static void RETRO_CALLCONV input_poll_cb(void) { }

/* Scripted pads, different for every player and over time. */
static uint32_t lcg(uint32_t x) { return x * 1664525u + 1013904223u; }

static int16_t RETRO_CALLCONV input_state_cb(unsigned port, unsigned device,
      unsigned index, unsigned id)
{
   uint32_t f = local_frame, r;
   if (port != 0)
      return 0;
   r = lcg(lcg((f / 8) * 7919u + (uint32_t)me * 104729u));
   if (device == RETRO_DEVICE_JOYPAD)
   {
      if (id == RETRO_DEVICE_ID_JOYPAD_START)
         return (f % 150) < 4;
      if (id == RETRO_DEVICE_ID_JOYPAD_B)    /* the N64 A button */
         return (f % 41) < 3;
      if (id == RETRO_DEVICE_ID_JOYPAD_Y)
         return ((r >> 8) & 7) == 0;
      if (id == RETRO_DEVICE_ID_JOYPAD_UP || id == RETRO_DEVICE_ID_JOYPAD_DOWN ||
          id == RETRO_DEVICE_ID_JOYPAD_LEFT || id == RETRO_DEVICE_ID_JOYPAD_RIGHT)
         return ((r >> 12) & 3) == (id - RETRO_DEVICE_ID_JOYPAD_UP) && ((r >> 20) & 1);
      return 0;
   }
   if (device == RETRO_DEVICE_ANALOG && index == RETRO_DEVICE_INDEX_ANALOG_LEFT)
      return (int16_t)(id == RETRO_DEVICE_ID_ANALOG_X ? (r & 0xFFFF) : (r >> 16));
   return 0;
}

#define SYM(name) do { *(void**)(&core.name) = dlsym(h, "retro_" #name); \
   if (!core.name) { fprintf(stderr, "missing retro_%s\n", #name); exit(1); } } while (0)

static int run_player(const char *so, const char *rom, const char *outdir,
      unsigned frames, unsigned join_at)
{
   char path[600];
   struct retro_game_info gi;
   void *h;

   snprintf(sysdir, sizeof(sysdir), "%s/sys-%d", outdir, me);
   mkdir(sysdir, 0755);
   snprintf(path, sizeof(path), "%s/trace-%d.txt", outdir, me);
   setenv("LUME_N64_LINK_TRACE", path, 1);

   h = dlopen(so, RTLD_NOW | RTLD_LOCAL);
   if (!h)
   {
      fprintf(stderr, "dlopen: %s\n", dlerror());
      return 1;
   }
   SYM(init); SYM(deinit); SYM(set_environment); SYM(set_video_refresh);
   SYM(set_audio_sample); SYM(set_audio_sample_batch); SYM(set_input_poll);
   SYM(set_input_state); SYM(set_controller_port_device); SYM(load_game);
   SYM(run); SYM(get_memory_data); SYM(get_memory_size);

   core.set_environment(env_cb);
   core.set_video_refresh(video_cb);
   core.set_audio_sample(audio_cb);
   core.set_audio_sample_batch(audio_batch_cb);
   core.set_input_poll(input_poll_cb);
   core.set_input_state(input_state_cb);
   core.init();
   memset(&gi, 0, sizeof(gi));
   gi.path = rom;
   if (!core.load_game(&gi))
   {
      fprintf(stderr, "player %d: load_game failed\n", me + 1);
      return 1;
   }
   if (me)
   {
      /* other save memory than the host's: the sync must bring the host's */
      uint8_t *save = core.get_memory_data(RETRO_MEMORY_SAVE_RAM);
      size_t n = core.get_memory_size(RETRO_MEMORY_SAVE_RAM), i;
      for (i = 0; save && i < n; i++)
         save[i] = (uint8_t)(lcg((uint32_t)(i + me)) >> 24);
   }
   if (!have_np)
   {
      fprintf(stderr, "player %d: the core has no netpacket interface\n", me + 1);
      return 1;
   }

   for (local_frame = 0; local_frame < frames; local_frame++)
   {
      if (!started && local_frame >= join_at)
      {
         started = true;
         if (me)
            send_frame(fds[0], 1, (uint16_t)me, NULL, 0);   /* connect */
         np.start((uint16_t)me, np_send, np_poll_receive);
      }
      if (started)
      {
         np_poll_receive();
         if (np.poll)
            np.poll();
      }
      core.run();
   }
   if (started && np.stop)
      np.stop();
   core.deinit();
   return 0;
}

int main(int argc, char **argv)
{
   const char *so, *rom, *outdir;
   unsigned frames, joins[MAX_CLIENTS];
   pid_t pids[MAX_CLIENTS + 1];
   int i, k, sv[MAX_CLIENTS + 1][2], status, fail = 0;

   if (argc < 5)
   {
      fprintf(stderr, "usage: %s core.so rom outdir frames [join...] [-o key=value]...\n", argv[0]);
      return 2;
   }
   so = argv[1]; rom = argv[2]; outdir = argv[3]; frames = (unsigned)atoi(argv[4]);
   for (i = 5; i < argc; i++)
   {
      if (!strcmp(argv[i], "-e") && i + 1 < argc)
      {
         char *eq = strchr(argv[++i], '=');
         if (eq)
         {
            *eq = 0;
            setenv(argv[i], eq + 1, 1);
         }
      }
      else if (!strcmp(argv[i], "-o") && i + 1 < argc)
      {
         char *eq = strchr(argv[++i], '=');
         if (eq && n_opts < 64)
         {
            *eq = 0;
            opt_keys[n_opts] = argv[i];
            opt_vals[n_opts++] = eq + 1;
         }
      }
      else if (n_clients < MAX_CLIENTS)
         joins[n_clients++] = (unsigned)atoi(argv[i]);
   }
   mkdir(outdir, 0755);
   signal(SIGPIPE, SIG_IGN);   /* a peer that finished first */

   for (k = 1; k <= n_clients; k++)
      if (socketpair(AF_UNIX, SOCK_STREAM, 0, sv[k]) < 0)
         return 1;

   for (k = 0; k <= n_clients; k++)
   {
      pids[k] = fork();
      if (pids[k] == 0)
      {
         int j;
         me = k;
         for (j = 0; j <= MAX_CLIENTS; j++)
            fds[j] = -1;
         if (k == 0)
         {
            for (j = 1; j <= n_clients; j++)
            {
               fds[j] = sv[j][0];
               close(sv[j][1]);
               fcntl(fds[j], F_SETFL, O_NONBLOCK);
            }
         }
         else
         {
            for (j = 1; j <= n_clients; j++)
            {
               close(sv[j][0]);
               if (j != k)
                  close(sv[j][1]);
            }
            fds[0] = sv[k][1];
            fcntl(fds[0], F_SETFL, O_NONBLOCK);
         }
         _exit(run_player(so, rom, outdir, frames, k ? joins[k - 1] : 0));
      }
   }
   for (k = 1; k <= n_clients; k++)
   {
      close(sv[k][0]);
      close(sv[k][1]);
   }
   for (k = 0; k <= n_clients; k++)
   {
      waitpid(pids[k], &status, 0);
      if (!WIFEXITED(status) || WEXITSTATUS(status))
      {
         fprintf(stderr, "player %d failed (status 0x%x)\n", k + 1, status);
         fail = 1;
      }
   }
   return fail;
}
