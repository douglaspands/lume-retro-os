/* neogeo-pocket-core 5.1: put in front of every C file of the core (-include) for the "dirty" build
 * of equal_test.sh. Memory from malloc comes filled with the byte of LUME_FILL, so a value that the
 * core uses without setting it first changes the run. */
#ifndef LUME_DIRTY_MALLOC_H
#define LUME_DIRTY_MALLOC_H
/* before the first header: files of the core that ask for GNU functions do it too late here */
#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif
#include <stdlib.h>
#include <string.h>

static __inline__ void *lume_dirty_malloc(size_t size)
{
	void *memory = malloc(size);
	const char *fill = getenv("LUME_FILL");

	if (memory)
		memset(memory, fill ? atoi(fill) : 0xA7, size);
	return memory;
}
#ifdef __cplusplus
#include <new>
/* the sound chips in C++: the constructor runs after the fill */
inline void *operator new(size_t size) { return lume_dirty_malloc(size); }
inline void operator delete(void *memory) throw() { free(memory); }
#else
#define malloc(size) lume_dirty_malloc(size)
#endif
#endif
