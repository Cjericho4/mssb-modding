# Fixed universal player tag: the same code for every matchup, so it can live in a game mode.
# C2 at 0x80017814 (fn_80017814 entry). Stock US disc, Rio 2.3.0.
# In: r3 = model record (r4-r6 are live arguments). Uses r0, r7-r12, ctr, cr0.
# key = 0x10 + team*9 + roster slot (0x10-0x21; no stock texture has these in byte 7).
# Any failed check leaves the textures as they came off the disc.
	lis 9,0x800E                # g_d_GameSettings.GameModeSelected must be 0 (exhibition)
	ori 9,9,0x8703
	lbz 0,0(9)
	cmpwi 0,0
	bne 9f
	lbz 7,0x256(3)              # team
	lbz 8,0x257(3)              # roster slot
	lbz 0,0x259(3)              # variant: 0 = low detail, 1 = high detail (batter, MVP)
	cmpwi 0,0
	beq 4f
	lbz 0,0x254(3)
	cmpwi 0,9
	bne 9f                      # other high-detail requests carry no usable identity
	lis 9,0x8035                # MVP: the request says team 0 slot 0, the real one is here
	ori 9,9,0x3B91              # StatsScreenScores.mvpRosterLoc[2], -1 until the match ends
	lbz 10,0(9)
	lbz 0,1(9)
	extsb 10,10
	extsb 0,0
	or. 9,10,0
	blt 3f
	b 9f                        # both set: unknown
3:	cmpwi 10,0
	blt 5f
	li 7,0
	mr 8,10
	b 4f
5:	cmpwi 0,0
	blt 4f                      # neither set: an ordinary batter
	li 7,1
	mr 8,0
4:	cmplwi 7,1
	bgt 9f
	cmplwi 8,8
	bgt 9f
	mulli 10,7,9                # the model must be the character in that roster row
	add 7,10,8
	mulli 8,7,0xA0
	lis 9,0x8035                # inMemRoster[team][slot].stats.CharID
	ori 9,9,0x3C04
	lhax 0,9,8
	lbz 8,0x252(3)
	extsb 8,8
	cmpw 0,8
	bne 9f
	addi 7,7,0x10
	lwz 8,8(3)
	lwz 9,0(8)
	add 9,8,9
	lhz 10,0(9)
	cmpwi 10,0
	beq 9f
	mtctr 10
	addi 11,9,4
6:	lwz 12,0(11)
	add 12,12,9
	stb 7,7(12)
	addi 11,11,0x20
	bdnz 6b
9:	stwu 1,-0x30(1)
