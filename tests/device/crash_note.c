/* What a program was running when it crashed, in a few KB (LD_PRELOAD, with CRASH_NOTE=FILE).
 *
 * A core dump of an emulator takes as much memory as the game. This keeps the registers, the map of the
 * memory and the bytes that really were at the program counter, at the return address and on the stack.
 * A core dump leaves out the code of the files: gdb shows the good copy of the PC, not a page read wrong.
 * The signal then takes its normal way: the program ends as it would without this. */
#define _GNU_SOURCE
#include <fcntl.h>
#include <signal.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/syscall.h>
#include <sys/uio.h>
#include <ucontext.h>
#include <unistd.h>

#define NOTE_PAGE 4096u

static int note = -1;
static char stack[32768];

static void text(const char *s)
{
	size_t n = 0;

	while (s[n])
		n++;
	if (write(note, s, n) < 0)
		return;
}

static void number(uintptr_t v)
{
	char b[2 * sizeof v + 1];
	int i;

	for (i = 2 * sizeof v - 1; i >= 0; i--, v >>= 4)
		b[i] = "0123456789abcdef"[v & 15];
	b[2 * sizeof v] = 0;
	text(b);
}

static void value(const char *name, uintptr_t v)
{
	text(name);
	text(" ");
	number(v);
	text("\n");
}

/* process_vm_readv gives an error for memory that is not there, where a plain read would crash again */
static void bytes(const char *name, uintptr_t from, size_t len)
{
	static unsigned char b[NOTE_PAGE];
	static char hex[2 * NOTE_PAGE + 1];
	struct iovec to = { b, len }, at = { (void *)from, len };
	ssize_t got = process_vm_readv(getpid(), &to, 1, &at, 1, 0);
	ssize_t i;

	for (i = 0; i < got; i++) {
		hex[2 * i] = "0123456789abcdef"[b[i] >> 4];
		hex[2 * i + 1] = "0123456789abcdef"[b[i] & 15];
	}
	hex[got > 0 ? 2 * got : 0] = 0;
	text("bytes ");
	text(name);
	text(" ");
	number(from);
	text(" ");
	text(hex);
	text("\n");
}

static void crashed(int sig, siginfo_t *info, void *context)
{
	const ucontext_t *u = context;
	uintptr_t pc, lr, sp;
	ssize_t n;
	int maps;
	char b[512];

	/* back to the normal end first: a crash in here must not come back */
	signal(sig, SIG_DFL);
	value("signal", sig);
	value("code", (uintptr_t)(unsigned)info->si_code);
	value("address", (uintptr_t)info->si_addr);
	value("thread", (uintptr_t)syscall(SYS_gettid));
	value("process", (uintptr_t)getpid());
#if defined(__arm__)
	{
		const unsigned long *r = &u->uc_mcontext.arm_r0;
		char name[4] = "r0";
		int i;

		for (i = 0; i < 13; i++) {
			name[1] = i < 10 ? '0' + i : '1';
			name[2] = i < 10 ? 0 : '0' + i - 10;
			value(name, r[i]);
		}
		value("cpsr", u->uc_mcontext.arm_cpsr);
		pc = u->uc_mcontext.arm_pc;
		lr = u->uc_mcontext.arm_lr;
		sp = u->uc_mcontext.arm_sp;
	}
#elif defined(__aarch64__)
	{
		char name[4] = "x0";
		int i;

		for (i = 0; i < 31; i++) {
			name[1] = i < 10 ? '0' + i : '0' + i / 10;
			name[2] = i < 10 ? 0 : '0' + i % 10;
			value(name, u->uc_mcontext.regs[i]);
		}
		pc = u->uc_mcontext.pc;
		lr = u->uc_mcontext.regs[30];
		sp = u->uc_mcontext.sp;
	}
#elif defined(__x86_64__)
	pc = u->uc_mcontext.gregs[REG_RIP];
	sp = u->uc_mcontext.gregs[REG_RSP];
	lr = pc;
#endif
	value("pc", pc);
	value("lr", lr);
	value("sp", sp);
	bytes("pc", pc & ~(uintptr_t)(NOTE_PAGE - 1), NOTE_PAGE);
	bytes("lr", lr & ~(uintptr_t)(NOTE_PAGE - 1), NOTE_PAGE);
	bytes("sp", sp, 1024);
	maps = open("/proc/self/maps", O_RDONLY | O_CLOEXEC);
	while (maps >= 0 && (n = read(maps, b, sizeof b)) > 0)
		if (write(note, b, n) < 0)
			break;
	text("end\n");
	/* a signal sent from outside does not come back by itself */
	if (info->si_code <= 0)
		raise(sig);
}

__attribute__((constructor)) static void watch(void)
{
	const char *file = getenv("CRASH_NOTE");
	stack_t alt = { .ss_sp = stack, .ss_size = sizeof stack };
	struct sigaction a = { .sa_sigaction = crashed, .sa_flags = SA_SIGINFO | SA_ONSTACK };

	if (!file || (note = open(file, O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0666)) < 0)
		return;
	sigaltstack(&alt, NULL);
	sigaction(SIGSEGV, &a, NULL);
	sigaction(SIGBUS, &a, NULL);
	sigaction(SIGILL, &a, NULL);
}
