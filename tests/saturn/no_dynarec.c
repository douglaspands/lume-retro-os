// The recompiler exists only for ARM. A native build of the emulator for a PC, used for the long
// runs QEMU is too slow for, runs the interpreter and links these in its place.
#include <stdint.h>
#include <stdlib.h>

unsigned int g_ls46_m;
volatile int g_firstslice_adapt_on;

uint32_t SH2DynGetLoopskip(void *context) { (void)context; return 0; }
int SH2DynRemoveInterruptHit(void *context, uint8_t vector) { (void)context; (void)vector; return 0; }

// The work RAM at a fixed place (patch 0013): plain memory here.
uint8_t *FastmemWram(uint32_t address, uint32_t size) { (void)address; return calloc(1, size); }
void FastmemWramFree(uint8_t *mem) { free(mem); }
