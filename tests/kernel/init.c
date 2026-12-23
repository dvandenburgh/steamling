/*
 * init.c: the only program in the boot test's initramfs (scripts/test-kernel.sh). It says the
 * kernel got as far as running a program, loads the modules it was given in order, says how that
 * went and switches the machine off. No C library, so a bare cross compiler can build it.
 */
#define AT_FDCWD (-100)
#define ENODEV 19
#define EEXIST 17

enum { NR_mount = 40, NR_openat = 56, NR_close = 57, NR_read = 63, NR_write = 64,
       NR_sync = 81, NR_nanosleep = 101, NR_reboot = 142, NR_finit_module = 273 };

static long call(long nr, long a, long b, long c, long d, long e)
{
	register long x8 asm("x8") = nr;
	register long x0 asm("x0") = a;
	register long x1 asm("x1") = b;
	register long x2 asm("x2") = c;
	register long x3 asm("x3") = d;
	register long x4 asm("x4") = e;

	asm volatile("svc 0" : "+r"(x0) : "r"(x8), "r"(x1), "r"(x2), "r"(x3), "r"(x4)
		     : "memory", "cc");
	return x0;
}

static void say(const char *s)
{
	long n = 0;

	while (s[n])
		n++;
	call(NR_write, 1, (long)s, n, 0, 0);
}

static void say_number(long n)
{
	char b[24];
	int i = sizeof(b) - 1;

	b[i] = 0;
	do {
		b[--i] = '0' + n % 10;
		n /= 10;
	} while (n);
	say(b + i);
}

static char list[65536];

void start(void)
{
	long fd, n, tried = 0, failed = 0;
	char *p, *name;
	long second[2] = { 1, 0 };

	call(NR_mount, (long)"dev", (long)"/dev", (long)"devtmpfs", 0, 0);
	call(NR_mount, (long)"proc", (long)"/proc", (long)"proc", 0, 0);
	call(NR_mount, (long)"sys", (long)"/sys", (long)"sysfs", 0, 0);
	say("\nboot-test: started\n");

	fd = call(NR_openat, AT_FDCWD, (long)"/modules/list", 0, 0, 0);
	n = fd < 0 ? 0 : call(NR_read, fd, (long)list, sizeof(list) - 1, 0, 0);
	for (p = list; n > 0 && *p;) {
		name = p;
		while (*p && *p != '\n')
			p++;
		if (*p)
			*p++ = 0;
		fd = call(NR_openat, AT_FDCWD, (long)name, 0, 0, 0);
		n = fd < 0 ? fd : call(NR_finit_module, fd, (long)"", 0, 0, 0);
		if (fd >= 0)
			call(NR_close, fd, 0, 0, 0, 0);
		tried++;
		/* No such hardware in the test machine is the normal answer of many drivers. */
		if (n < 0 && n != -ENODEV && n != -EEXIST) {
			failed++;
			say("boot-test: module failed: ");
			say(name);
			say(" (error ");
			say_number(-n);
			say(")\n");
		}
		n = 1;
	}
	/* What the modules set going gets a moment to go wrong. */
	if (tried)
		call(NR_nanosleep, (long)second, 0, 0, 0, 0);
	say("boot-test: modules tried ");
	say_number(tried);
	say(", failed ");
	say_number(failed);
	say("\nboot-test: finished\n");
	call(NR_sync, 0, 0, 0, 0, 0);
	call(NR_reboot, 0xfee1dead, 672274793, 0x4321fedc, 0, 0);
	for (;;)
		call(NR_nanosleep, (long)second, 0, 0, 0, 0);
}

asm(".globl _start\n_start:\n\tmov x29, xzr\n\tmov x30, xzr\n\tbl start\n");
