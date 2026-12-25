# Extra park pages, part 2: mark the park's pictures when it loads. Built twice, for two places in game.rel:
#   PROPS=0  0x8064506C, updateStadiumFileHeaders: the park itself (list already holds real addresses)
#   PROPS=1  0x806F8E80, processStadiumFileObjects: moving props and the team star (list still holds offsets)
# r30 = texture list in both. Free: r0, r3-r12, ctr, cr.
# Changes byte 7 of each picture once; pictures shared by two entries are skipped the second time.
	lis 9,0x800E
	ori 9,9,0x86FC
	lbz 0,7(9)                      # exhibition only. Rio's night option is an exhibition in the minigame version of the park
	cmpwi 0,0
	bne 9f
	lbz 3,0x57(9)                   # page
	cmpwi 3,0
	beq 9f
	cmplwi 3,MAXPAGE
	bgt 9f
	lhz 4,0(30)
	cmpwi 4,0
	beq 9f
	li 5,0
	mr 6,30
1:	lwz 7,4(6)
	cmpwi 7,0
	beq 4f
	mr 8,30                         # seen before?
	b 3f
2:	lwz 10,4(8)
	cmplw 10,7
	beq 4f
	addi 8,8,0x20
3:	cmplw 8,6
	blt 2b
	cmpwi 7,0                       # an offset, or an address (0x80...)?
	blt 5f
	add 7,7,30
5:	lbz 10,7(7)
	xor 10,10,3
	stb 10,7(7)
	dcbst 0,7
4:	addi 6,6,0x20
	addi 5,5,1
	cmpw 5,4
	blt 1b
	sync
	.if PROPS == 0                  # the round scoreboard sign is mirrored by day but not at night: give the night one its own name
	lis 9,0x800E
	ori 9,9,0x86FC
	lbz 0,9(9)                      # Mario Stadium only
	lbz 5,0xA(9)                    # 1 = the night version
	cmpwi 0,0
	bne 11f
	cmpwi 5,1
	bne 11f
	lwz 7,4+0x20*110(30)
	lbz 10,7(7)
	xori 10,10,4
	stb 10,7(7)
	dcbst 0,7
	sync
11:
	.endif
	.if PROPS == 0                  # hazards for this page and park, before the park's own loader runs
	lis 9,0x800E
	ori 9,9,0x86FC
	lbz 3,0x57(9)
	lbz 0,9(9)                      # StadiumID
	slwi 3,3,8
	add 3,3,0
	addi 3,3,1
	bl 6f                           # the return address is already saved by this function
	.include "hazards.inc"
6:	mflr 4
7:	lwz 5,0(4)
	cmpwi 5,0
	beq 9f
	cmpw 1,5,3
	lwz 6,4(4)
	lwz 5,8(4)
	addi 4,4,12
	mtctr 5
8:	lwz 0,0(4)
	addi 4,4,4
	bne 1,10f
	stw 0,0(6)
	dcbst 0,6
	sync
	icbi 0,6
10:	addi 6,6,4
	bdnz 8b
	isync
	b 7b
	.endif
9:	.if PROPS                       # the replaced instruction
	mr 3,30
	.else
	mr 3,28
	.endif
