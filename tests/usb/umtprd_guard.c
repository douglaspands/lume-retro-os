/*
 * The guarded storage of the patched umtprd (second-card 2.6), without USB: this program is
 * linked with every object of umtprd but its main and its USB side, and plays the PC.
 * Run by tests/usb/test_umtprd.sh: /roms is a folder, /card a mounted card of 8 MiB.
 */
#include "buildconf.h"

#include <fcntl.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <termios.h>
#include <unistd.h>
#include <sys/file.h>
#include <sys/mount.h>
#include <sys/stat.h>
#include <sys/statvfs.h>

#include "mtp.h"
#include "mtp_cfg.h"
#include "mtp_constant.h"
#include "usb_gadget.h"
#include "usb_gadget_fct.h"
#include "msgqueue.h"

#define ROMS 0xFFFF0001
#define CARD 0xFFFF0002
#define LOCK "/run/pc"
#define PACKET 8192
#define PART "/card/.lume-mtp.part"

mtp_ctx * mtp_context;

/* the USB side: what the PC sends next, and what it got */
static unsigned char out[PACKET];
static int out_size = -1;
static unsigned char * body;      /* the data of a SendObject, sent after its first packet */
static long body_left, body_sent;
static int zlp;
static long hook_at = -1;
static void (*hook)( void );
static int pc_leaves;             /* the cable goes out at hook_at */
static unsigned char in[1 << 16];
static int in_size;
static uint32_t answer, new_handle;
static uint16_t format;           /* of the object announced: 0x3001 is a folder */
static volatile int events, event_stuck, reads_events = 1;
static volatile uint32_t last_event;

int read_usb( usb_gadget * ctx, unsigned char * buffer, int maxsize )
{
	int n;

	if( out_size >= 0 )
	{
		n = out_size;
		memcpy( buffer, out, n );
		out_size = -1;
		return n;
	}
	if( hook_at >= 0 && body_sent >= hook_at )
	{
		hook_at = -1;
		if( hook )
			hook();
		if( pc_leaves )
			return -1;
	}
	n = body_left < maxsize ? body_left : maxsize;
	if( !n && !zlp )
	{
		printf( "FAIL a read the PC never answers\n" );
		exit( 1 );
	}
	memcpy( buffer, body, n );
	body += n;
	body_left -= n;
	body_sent += n;
	if( n < maxsize )
		zlp = 0;
	return n;
}

int write_usb( usb_gadget * ctx, int channel, unsigned char * buffer, int size )
{
	if( channel == EP_DESCRIPTOR_INT_IN )
	{
		while( !reads_events )
		{
			event_stuck = 1;
			usleep( 1000 );
		}
		last_event = buffer[6] | buffer[7] << 8;
		events++;
		return size;
	}
	if( size >= 12 && buffer[4] == MTP_CONTAINER_TYPE_RESPONSE && buffer[5] == 0 )
		answer = buffer[6] | buffer[7] << 8;
	/* SendObjectInfo: storage, parent, handle */
	if( size >= 24 && buffer[4] == MTP_CONTAINER_TYPE_RESPONSE && buffer[5] == 0 )
		new_handle = buffer[20] | buffer[21] << 8 | buffer[22] << 16 | (uint32_t)buffer[23] << 24;
	if( size <= (int)sizeof(in) )
	{
		memcpy( in, buffer, size );
		if( !( size >= 12 && buffer[4] == MTP_CONTAINER_TYPE_RESPONSE ) )
			in_size = size;
	}
	return size;
}

int is_usb_up( usb_gadget * ctx ) { return 1; }

static int fails;

static void check( const char * what, int ok )
{
	printf( "%s   %s\n", ok ? "ok  " : "FAIL", what );
	fails += !ok;
}

static void put32( unsigned char * p, uint32_t v ) { p[0] = v; p[1] = v >> 8; p[2] = v >> 16; p[3] = v >> 24; }
static uint32_t get32( unsigned char * p ) { return p[0] | p[1] << 8 | p[2] << 16 | (uint32_t)p[3] << 24; }

static uint32_t command( uint16_t code, uint32_t a, uint32_t b, uint32_t c )
{
	put32( out, 24 );
	out[4] = MTP_CONTAINER_TYPE_COMMAND; out[5] = 0;
	out[6] = code; out[7] = code >> 8;
	put32( out + 8, 7 );
	put32( out + 12, a ); put32( out + 16, b ); put32( out + 20, c );
	out_size = 24;
	answer = 0;
	in_size = 0;
	mtp_incoming_packet( mtp_context );
	return answer;
}

static unsigned char info[PACKET];

static uint32_t announce( uint32_t storage, uint32_t parent, const char * name, uint32_t size )
{
	unsigned char * d = info + 12;
	int i, n = strlen( name ) + 1;

	memset( info, 0, sizeof(info) );
	put32( info, 12 + 0x35 + n * 2 );
	info[4] = MTP_CONTAINER_TYPE_DATA;
	info[6] = MTP_OPERATION_SEND_OBJECT_INFO & 0xFF; info[7] = MTP_OPERATION_SEND_OBJECT_INFO >> 8;
	d[4] = format; d[5] = format >> 8;
	put32( d + 8, size );
	d[0x34] = n;
	for( i = 0; i < n; i++ )
		d[0x35 + i * 2] = name[i];
	/* the data set is read by the operation itself */
	body = info; body_left = 12 + 0x35 + n * 2; body_sent = 0; zlp = 0;
	return command( MTP_OPERATION_SEND_OBJECT_INFO, storage, parent, 0 );
}

static unsigned char * file;

static uint32_t send_data( long size )
{
	long first = size < PACKET - 12 ? size : PACKET - 12;

	answer = 0;
	command( MTP_OPERATION_SEND_OBJECT, 0, 0, 0 );
	if( answer )
		return answer;
	put32( out, 12 + size );
	out[4] = MTP_CONTAINER_TYPE_DATA;
	memcpy( out + 12, file, first );
	out_size = 12 + first;
	body = file + first; body_left = size - first; body_sent = 0;
	zlp = ( size + 12 ) % PACKET == 0;
	mtp_incoming_packet( mtp_context );
	return answer;
}

static uint32_t send_file( uint32_t storage, const char * name, long size )
{
	uint32_t r = announce( storage, 0xFFFFFFFF, name, size );

	return r == MTP_RESPONSE_OK ? send_data( size ) : r;
}

static int there( const char * path ) { return !access( path, F_OK ); }

static int same( const char * path, long size )
{
	unsigned char * got = malloc( size + 1 );
	int fd = open( path, O_RDONLY ), ok;
	long n = 0, r;

	while( fd >= 0 && n <= size && ( r = read( fd, got + n, size + 1 - n ) ) > 0 )
		n += r;
	ok = fd >= 0 && n == size && !memcmp( got, file, size );
	if( fd >= 0 )
		close( fd );
	free( got );
	return ok;
}

/* the one that takes the card out: can it have the exclusive lock? */
static int can_leave( void )
{
	int fd = open( LOCK, O_RDWR ), ok = !flock( fd, LOCK_EX | LOCK_NB );

	close( fd );
	return ok;
}

static int storages( void )
{
	if( command( MTP_OPERATION_GET_STORAGE_IDS, 0, 0, 0 ) != MTP_RESPONSE_OK )
		return -1;
	return get32( in + 12 );
}

static int listed( uint32_t storage )
{
	if( command( MTP_OPERATION_GET_OBJECT_HANDLES, storage, 0, 0xFFFFFFFF ) != MTP_RESPONSE_OK )
		return -1;
	return get32( in + 12 );
}

/* up to 3 s for a thread of umtprd */
static int soon( int (*done)( void ) )
{
	int i;

	for( i = 0; i < 300 && !done(); i++ )
		usleep( 10000 );
	return done();
}

static int mounted( void ) { return !( mtp_context->storages[1].flags & UMTP_STORAGE_NOTMOUNTED ); }
static int hidden( void ) { return !mounted(); }
static int stuck( void ) { return event_stuck; }
static int told( void ) { return events > 0; }

static int left_mid;
static void ask_to_leave( void ) { left_mid = can_leave(); }
static void pull_out( void ) { umount2( "/card", MNT_DETACH ); }
static void hide( void ) { send_message_queue( "unmount:ROMS SD2" ); }

static void fill( const char * path, int leave_kb )
{
	static char block[1024];
	struct statvfs v;
	int fd = open( path, O_CREAT | O_WRONLY, 0666 );

	while( !fstatvfs( fd, &v ) && v.f_bavail * v.f_frsize > (unsigned long)leave_kb * 1024 && write( fd, block, 1024 ) == 1024 );
	close( fd );
}

static char fill_path[] = "/card/other";
static void fill_now( void ) { fill( fill_path, 0 ); }
static void fill_roms( void ) { fill( "/roms/other", 0 ); }

/*
 * The power cut (tests/usb/umtprd_cut_vm.py), on a real FAT32 at /card: a file goes over one of the same
 * name and the machine is reset before the step `cut_at` (the wrapped calls), or right after the answer.
 */
static int cut_at = -1, cut_step;

static void step( void )
{
	int fd;

	if( cut_at < 0 || cut_step++ != cut_at )
		return;
	tcdrain( 1 );       /* what was printed is out before the reset */
	fd = open( "/proc/sysrq-trigger", O_WRONLY );
	if( write( fd, "b", 1 ) == 1 )
		sleep( 10 );
	_exit( 3 );
}

#ifdef CUT
int __real_rename( const char * from, const char * to );
int __real_fsync( int fd );
int __wrap_rename( const char * from, const char * to ) { step(); return __real_rename( from, to ); }
int __wrap_fsync( int fd ) { step(); return __real_fsync( fd ); }
#endif

static int cut_main( const char * what )
{
	uint32_t r;

	if( !strcmp( what, "after" ) )
	{
		int old = same( "/card/game", 1000 ), new = same( "/card/game", 3000000 );

		printf( "AFTER %s\n", old ? "old" : new || same( "/card/new/in/game", 3000000 ) ? "new" : "LOST" );
		return 0;
	}
	if( !strcmp( what, "folder" ) )
	{
		/* two folders the PC makes, a file in the last one, and the cut right after its answer */
		format = 0x3001;
		if( announce( CARD, 0xFFFFFFFF, "new", 0 ) != MTP_RESPONSE_OK || announce( CARD, new_handle, "in", 0 ) != MTP_RESPONSE_OK )
			return 1;
		format = 0;
		r = announce( CARD, new_handle, "game", 3000000 );
		if( r == MTP_RESPONSE_OK )
			r = send_data( 3000000 );
		printf( "ANSWERED %x\n", r );
		cut_at = cut_step = 0;
		step();
		return 1;
	}
	if( send_file( CARD, "game", 1000 ) != MTP_RESPONSE_OK )
		return 1;
	sync();
	cut_at = atoi( what );
	r = send_file( CARD, "game", 3000000 );
	printf( "ANSWERED %x\n", r );
	cut_step = cut_at;
	step();
	return 1;
}

int main( int argc, char ** argv )
{
	long i;
	int fd;
	uint32_t handle, r;
	char roms[] = "\"/roms\" \"ROMS\" \"rw\"";
	char card[] = "\"/card\" \"ROMS SD2\" \"rw,removable,notmounted,guard=" LOCK "\"";

	setvbuf( stdout, NULL, _IOLBF, 0 );
	alarm( 60 );
	file = malloc( 6 << 20 );
	for( i = 0; i < 6 << 20; i++ )
		file[i] = i * 31 + ( i >> 9 );
	close( open( LOCK, O_CREAT | O_RDWR, 0660 ) );

	/* left in the queue by a daemon that is gone */
	send_message_queue( "mount:ROMS SD2" );
	mtp_context = mtp_init_responder();
	mtp_context->wrbuffer = malloc( PACKET );
	mtp_context->rdbuffer = malloc( PACKET );
	mtp_context->rdbuffer2 = malloc( PACKET );
	mtp_context->usb_wr_buffer_max_size = mtp_context->usb_rd_buffer_max_size = PACKET;
	mtp_context->max_packet_size = 512;
	mtp_context->usb_cfg.show_hidden_files = 1;
	mtp_add_storage_from_line( mtp_context, roms, 0 );
	mtp_add_storage_from_line( mtp_context, card, 0 );
	command( MTP_OPERATION_OPEN_SESSION, 1, 0, 0 );
	usleep( 200000 );

	if( argc > 1 )
	{
		send_message_queue( "mount:ROMS SD2" );
		return soon( mounted ) ? cut_main( argv[1] ) : 2;
	}

	printf( "### no card 2: as before\n" );
	check( "one storage only, also with an old command in the queue", storages() == 1 && hidden() );
	check( "a file goes to card 1", send_file( ROMS, "a", 100000 ) == MTP_RESPONSE_OK && same( "/roms/a", 100000 ) );
	check( "card 2 takes nothing and lists nothing", send_file( CARD, "a", 1000 ) == MTP_RESPONSE_STORE_NOT_AVAILABLE && listed( CARD ) == -1 && !there( "/card/a" ) );
	check( "using card 1 does not hold card 2", can_leave() );

	printf( "### card 2 comes in with the cable on\n" );
	send_message_queue( "mount:ROMS SD2" );
	check( "the PC is told, and lists both", soon( mounted ) && soon( told ) && last_event == MTP_EVENT_STORE_ADDED && storages() == 2 );
	left_mid = -1; hook = ask_to_leave; hook_at = 100000;
	check( "a file goes to card 2 whole", send_file( CARD, "one", 5000000 ) == MTP_RESPONSE_OK && same( "/card/one", 5000000 ) && !there( PART ) );
	check( "asked to leave in the middle: refused", left_mid == 0 );
	check( "after it: free", can_leave() );
	check( "sizes around a packet", send_file( CARD, "s", PACKET - 12 ) == MTP_RESPONSE_OK && same( "/card/s", PACKET - 12 ) &&
		send_file( CARD, "s", 2 * PACKET - 12 ) == MTP_RESPONSE_OK && same( "/card/s", 2 * PACKET - 12 ) &&
		send_file( CARD, "s", 1 ) == MTP_RESPONSE_OK && same( "/card/s", 1 ) &&
		send_file( CARD, "s", 0 ) == MTP_RESPONSE_OK && same( "/card/s", 0 ) );
	check( "listed: two files", listed( CARD ) == 2 );
	check( "announced only: no file with its name, and the card is held", announce( CARD, 0xFFFFFFFF, "two", 1000 ) == MTP_RESPONSE_OK && !there( "/card/two" ) && !can_leave() );
	check( "then sent", send_data( 1000 ) == MTP_RESPONSE_OK && same( "/card/two", 1000 ) && can_leave() );

	printf( "### a file edited in place (Android extension)\n" );
	handle = mtp_context->SendObjInfoHandle;
	check( "held from the begin to the end", command( MTP_OPERATION_BEGIN_EDIT_OBJECT, handle, 0, 0 ) == MTP_RESPONSE_OK && !can_leave() &&
		storages() == 2 && !can_leave() && command( MTP_OPERATION_END_EDIT_OBJECT, handle, 0, 0 ) == MTP_RESPONSE_OK && can_leave() );

	printf( "### a copy that does not end\n" );
	hook = NULL; pc_leaves = 1; hook_at = 100000;
	send_file( CARD, "cut", 1000000 );
	pc_leaves = 0;
	check( "the cable goes out: no file", !there( "/card/cut" ) && !there( PART ) );
	pc_leaves = 1; hook_at = 100000;
	check( "a second copy starts", send_file( CARD, "two", 500000 ) != MTP_RESPONSE_STORAGE_FULL );
	pc_leaves = 0;
	check( "over a file that was there: the old one stays whole", same( "/card/two", 1000 ) && !there( PART ) );
	announce( CARD, 0xFFFFFFFF, "short", 50000 );
	check( "less than it said: an error and no file", send_data( 40000 ) == MTP_RESPONSE_INCOMPLETE_TRANSFER && !there( "/card/short" ) && !there( PART ) );
	check( "too big for the card: refused before it starts", announce( CARD, 0xFFFFFFFF, "big", 100 << 20 ) == MTP_RESPONSE_STORAGE_FULL );
	hook = fill_now; hook_at = 100000;
	check( "the card fills up: an error and no file", send_file( CARD, "full", 1000000 ) == MTP_RESPONSE_STORAGE_FULL && !there( "/card/full" ) && !there( PART ) && can_leave() );
	unlink( fill_path );
	check( "and the next one goes", send_file( CARD, "full", 100000 ) == MTP_RESPONSE_OK && same( "/card/full", 100000 ) );

	printf( "### hidden while a file is on its way\n" );
	hook = hide; hook_at = 100000;
	r = send_file( CARD, "last", 1000000 );
	check( "the file ends first, whole", r == MTP_RESPONSE_OK && same( "/card/last", 1000000 ) );
	check( "then the card is gone for the PC", soon( hidden ) && storages() == 1 && send_file( CARD, "no", 1000 ) == MTP_RESPONSE_STORE_NOT_AVAILABLE && !there( "/card/no" ) );
	send_message_queue( "mount:ROMS SD2" ); soon( mounted );
	announce( CARD, 0xFFFFFFFF, "between", 1000 );
	hide(); soon( hidden );
	r = send_data( 1000 );
	check( "hidden between the two halves: an error and no file", r != MTP_RESPONSE_OK && !there( "/card/between" ) && !there( PART ) && can_leave() );

	printf( "### a PC that reads no events\n" );
	reads_events = 0;
	send_message_queue( "mount:ROMS SD2" );
	check( "the event waits", soon( mounted ) && soon( stuck ) );
	check( "the copies go on, on both cards", send_file( ROMS, "b", 1000000 ) == MTP_RESPONSE_OK && same( "/roms/b", 1000000 ) &&
		send_file( CARD, "b", 1000000 ) == MTP_RESPONSE_OK && same( "/card/b", 1000000 ) );
	hide();
	check( "and the card can still be hidden", soon( hidden ) && storages() == 1 );
	events = 0;
	reads_events = 1;
	check( "told when it reads again", soon( told ) );
	send_message_queue( "mount:ROMS SD2" ); soon( mounted );

	printf( "### on its way out\n" );
	fd = open( LOCK, O_RDWR );
	flock( fd, LOCK_EX );
	check( "the lock is taken: card 2 answers nothing, card 1 goes on", send_file( CARD, "late", 1000 ) == MTP_RESPONSE_STORE_NOT_AVAILABLE && !there( "/card/late" ) &&
		send_file( ROMS, "c", 1000 ) == MTP_RESPONSE_OK );
	close( fd );
	unlink( LOCK );
	check( "no lock file: not used, and not made", send_file( CARD, "late", 1000 ) == MTP_RESPONSE_STORE_NOT_AVAILABLE && !there( LOCK ) );
	close( open( LOCK, O_CREAT | O_RDWR, 0660 ) );

	printf( "### pulled out in the middle\n" );
	hook = pull_out; hook_at = 100000;
	r = send_file( CARD, "gone", 1000000 );
	check( "an error, and nothing in the empty folder", r != MTP_RESPONSE_OK && r != 0 && !there( "/card/gone" ) && !there( PART ) );
	check( "nothing goes to the empty folder, before anybody hides it", send_file( CARD, "gone", 1000 ) == MTP_RESPONSE_STORE_NOT_AVAILABLE && !there( "/card/gone" ) && can_leave() );
	check( "card 1 goes on", send_file( ROMS, "d", 1000 ) == MTP_RESPONSE_OK && same( "/roms/d", 1000 ) );

	printf( "### card 1 fills up\n" );
	check( "a small card 1", !mount( "tmpfs", "/roms", "tmpfs", 0, "size=4m" ) );
	hook = fill_roms; hook_at = 100000;
	check( "the PC gets the error", send_file( ROMS, "full", 1000000 ) == MTP_RESPONSE_STORAGE_FULL );
	unlink( "/roms/other" );
	check( "and the next one goes", send_file( ROMS, "full", 1000000 ) == MTP_RESPONSE_OK && same( "/roms/full", 1000000 ) );

	printf( fails ? "%d FAILED\n" : "all passed\n", fails );
	return !!fails;
}
