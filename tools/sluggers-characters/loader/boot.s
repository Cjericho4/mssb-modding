# Two pieces that call the rest. build.py sets EVERY and NEXT: distances inside the block, counted from the start of the piece.
;@ frame
# in front of page hook 1 (main loop, every frame): run the per-frame part of files.s, then go on to the page hook
hook:	stwu 1,-0x20(1)
	stw 0,8(1)
	stw 10,0xC(1)                   # that part uses r10 to r12
	stw 11,0x10(1)
	stw 12,0x14(1)
	mflr 0
	stw 0,0x24(1)
	mfcr 0
	stw 0,0x18(1)
	mfxer 0
	stw 0,0x1C(1)
	bl hook+EVERY
	lwz 0,0x1C(1)
	mtxer 0
	lwz 0,0x18(1)
	mtcr 0
	lwz 0,0x24(1)
	mtlr 0
	lwz 12,0x14(1)
	lwz 11,0x10(1)
	lwz 10,0xC(1)
	lwz 0,8(1)
	addi 1,1,0x20
	b hook+NEXT
;@ link
# at the end of OSLink: a part of the game (menus.rel or game.rel) has just been put in memory. guard_link checks it and writes our
# branches into it. r3 is OSLink's answer: keep it.
hook:	stwu 1,-0x20(1)
	mflr 0
	stw 0,0x24(1)
	stw 3,8(1)
	lis 3,0x817F
	ori 3,3,0xD9C0
	lwz 12,0x34(3)                  # guard_link
	mtctr 12
	bctrl
	lwz 3,8(1)
	lwz 0,0x24(1)
	mtlr 0
	addi 1,1,0x20
	blr
