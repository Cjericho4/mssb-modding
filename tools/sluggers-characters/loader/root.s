# The root: the first part of the loader that runs, at the same address in every mod (0x817FD9C0). The program fills in the numbers at its
# start (see guard.c, struct Root). The mod file replaces one instruction of the game, the first of main(), with a branch to "entry".
;@ root
hook:	.space 0x80
entry:	stwu 1,-0x50(1)
	stw 0,0x10(1)
	stmw 3,-0x80(1)                 # below the frame for a moment is not safe with interrupts; they are still off here
	mflr 0
	stw 0,0x54(1)
	mfcr 0
	stw 0,0x14(1)
	addi 1,1,-0x90
	lis 3,0x817F
	ori 3,3,0xD9C0
	lwz 12,0x30(3)                  # guard_install
	mtctr 12
	bctrl
	addi 1,1,0x90
	lwz 0,0x14(1)
	mtcr 0
	lwz 0,0x54(1)
	mtlr 0
	lmw 3,-0x80(1)
	lwz 0,0x10(1)
	addi 1,1,0x50
	stwu 1,-0x30(1)                 # the replaced instruction
	lis 12,0x8000
	ori 12,12,0x9184
	mtctr 12
	bctr
	.balign 32
poke:	stw 4,0(3)                      # poke(address, word): write an instruction and make the processor see it
	dcbst 0,3
	sync
	icbi 0,3
	sync
	isync
	blr
	.balign 32
quiet:	mfmsr 3                         # quiet(): interrupts off for good (before the message screen)
	rlwinm 3,3,0,17,15
	mtmsr 3
	isync
	blr
