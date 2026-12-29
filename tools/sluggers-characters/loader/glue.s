# Called by every page hook: r0 = hook number, r11 = the hooked function's own LR. Saves all integer registers, calls lib(id, regs, table), restores.
glue:	stwu 1,-0xB0(1)
	stmw 3,0x14(1)
	stw 0,8(1)
	mflr 0
	stw 0,0xB4(1)
	mfcr 0
	stw 0,0x90(1)
	mfxer 0
	stw 0,0x94(1)
	lwz 3,8(1)
	addi 4,1,8
	bl 1f
1:	mflr 5
	subi 5,5,1b-glue+GLUE           # GLUE: where this is in the table
	lwz 0,0xC(5)
	add 0,0,5
	mtctr 0
	bctrl
	lwz 0,0x90(1)
	mtcr 0
	lwz 0,0x94(1)
	mtxer 0
	lwz 0,0xB4(1)
	mtlr 0
	lwz 0,8(1)
	lmw 3,0x14(1)
	addi 1,1,0xB0
	blr
