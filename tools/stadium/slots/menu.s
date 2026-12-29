# Extra park pages, part 1: Up / Down on the Select Ball Park screen.
# C2 at 0x8065055C (menus.rel stadiumSelectControls, right after the Left test). USA disc, Rio 2.3.0.
# Live here: r0 (random-roll flag), r4 (repeating input), r5 (new input), r6 (0), r9 (game mode). Free: r3, r7, r8, r10-r12, ctr, cr.
# The page is kept in the art itself: byte 7 of every park picture is the stock byte XOR the page (0 = normal parks).
# A freshly loaded menu is therefore always page 0. PAGE holds the choice for the match.
	.set PAGE,0x57                  # g_d_GameSettings + 0x57, a byte nothing uses
	.set TEX,42                     # park pictures are textures 0-42 of the menu file; 8 is the selection frame
	cmpwi 9,0                       # exhibition only
	bne 9f
	lis 3,0x8024                    # textureContainerTags 0x8023D6C0: find the file loaded under tag 6
	subi 3,3,0x2940
	lis 7,0x803C                    # textureContainerSlots 0x803C4BE0, texture list at +0x34
	ori 7,7,0x4C14
	li 8,20
	mtctr 8
1:	lha 8,0(3)
	cmpwi 8,6
	beq 2f
	addi 3,3,2
	addi 7,7,0x3C
	bdnz 1b
	b 9f
2:	lwz 7,0(7)
	lwz 3,4(7)                      # picture 0
	lbz 3,7(3)
	xori 3,3,STOCK                  # r3 = page shown now
	cmplwi 3,MAXPAGE
	bgt 9f                          # not the file we know: do nothing
	mr 8,3                          # r8 = page wanted
	lis 10,0x803C                   # gameSetUpStep.currentCharacterSelectProcess[0]: 0 when no animation is running
	ori 10,10,0x670D
	lbz 10,0(10)
	cmpwi 10,0
	bne 4f
	andi. 10,5,8                    # Up
	beq 3f
	addi 8,8,1
	cmplwi 8,MAXPAGE
	ble 4f
	li 8,0
	b 4f
3:	andi. 10,5,4                    # Down
	beq 4f
	subi 8,8,1
	cmpwi 8,0
	bge 4f
	li 8,MAXPAGE
4:	lis 10,0x800E
	ori 10,10,0x86FC
	stb 8,PAGE(10)
	xor. 3,3,8
	beq 9f
	li 8,TEX+1
	mtctr 8
	li 8,0
5:	cmpwi 8,8
	beq 6f
	lwz 11,4(7)
	lbz 12,7(11)
	xor 12,12,3
	stb 12,7(11)
	dcbst 0,11
6:	addi 7,7,0x20
	addi 8,8,1
	bdnz 5b
	sync
	lis 11,0x8064                   # cursorSndFx(Right), then leave the function: the press has been used
	ori 11,11,0x0CC8
	mtctr 11
	li 3,2
	bctrl
	lis 11,0x8065
	ori 11,11,0x0710
	mtctr 11
	bctr
9:	rlwinm. 3,4,0,30,30             # the replaced instruction
