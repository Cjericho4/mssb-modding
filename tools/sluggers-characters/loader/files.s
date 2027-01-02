# The files of the new characters: a marked place in the roster loads its own body, animations and hands.
#
# build.py cuts this file at the lines that begin with ";@"; the rest is ordinary PowerPC assembly. "0x..." is the address that is hooked. For
# parts of the game that are loaded later: "if" (another address, the word that must be there) "was" (the original instruction).
#
#   inMemRoster[team][slot] + 6   the mark: 0 = original character, k = new character k (1 to 32). The game does not use the bytes +5 to
#                                 +0x1D; a code of Rio uses +5. The character ID in the row stays the ID of the base, so that voice and Rio's
#                                 records keep working.
#   actor record + 0x253          the "file ID": the base's ID, or 95 + k. The game does not use this byte. The code that loads files and
#                                 shares loaded animations is pointed at this byte instead of +0x252. So a DK and a new character on DK's
#                                 place never share a body, animations or a glove.
#   File IDs 96 to 127 would read their entries from inside the pictures of the memory card (0x800F8198.., 0x800F8F78..). Nothing loads
#   files from there, so ARAMTransfer can recognise those addresses and take the entry from our table. There are no more: above 127 the
#   game takes the number for a negative one, and behind 0x800FB578 stands the entry of the sky.
#
# N, KOWN and TOFF are set by build.py. All this code is one block, so the distance from a hook to the table is known (TOFF).
# "table rD,rT" puts the table's address in rD; rT keeps LR meanwhile. No word of the game's memory is used.
	.set K,95
	.macro table rD,rT
	mflr \rT
	bl 9f
9:	mflr \rD
	mtlr \rT
	addis \rD,\rD,(TOFF-(9b-hook))@ha
	addi \rD,\rD,(TOFF-(9b-hook))@l
	.endm
	.set LENT,0x100
# keeps the size in r7 + \file at r11 + \keep, and puts the biggest one of r10 + \file, + \step ... there
	.macro largest file,step,keep
	lwz 5,\file(7)
	stw 5,\keep(11)
	clrlwi 5,5,4
	addi 9,10,\file
	li 6,N
	mtctr 6
77:	lwz 0,0(9)
	clrlwi 0,0,4
	cmplw 0,5
	ble 78f
	mr 5,0
78:	addi 9,9,\step
	bdnz 77b
	stw 5,\file(7)
	.endm
	.macro giveback file
	lwzu 0,4(11)
	stw 0,\file(7)
	.endm
hook:
	.set FROW,304                   # 19 file entries of 16 bytes
	.set HROW,96                    # 6 hand files
	.set IROW,64                    # info: base ID, saved sizes
	.set FTAB,0x20                  # table layout: 0x20 header, N file rows, N hand rows, N info rows
	.set HTAB,FTAB+N*FROW
	.set ITAB,HTAB+N*HROW

;@ run every frame, and home of the table; in the menus, clear old file IDs
	b 0f
	.balign 8
TABLE:	.incbin "table.bin"
	.balign 4
0:
	lis 10,0x800F                   # scene id 0x800E877C: 4 = menus.rel
	lhz 11,0x877C-0x10000(10)
	cmpwi 11,4
	bne 3f
	lis 10,0x8037                   # hugeAnimStruct 0x8036E548, 13 records of 0x27C at +0xC04
	subi 10,10,0x1AB8-0xE57
	li 11,13
	li 12,0
2:	stb 12,0(10)
	addi 10,10,0x27C
	subic. 11,11,1
	bne 2b
3:	blr

;@ 0x80017634  fn_8001758C: an actor record gets its character
	stb 5,0x252(31)                 # the replaced instruction. r5 ID, r6+r7+r4 = roster row, r10 near body, r29 actor number
	add 9,6,7
	add 9,9,4
	cmplwi 1,10,1                   # cutscene loads name no real row: find it
	bne 1,2f
	cmpwi 1,29,12                   # 12 near = the human team's captain
	lis 11,0x8035
	beq 1,1f
	cmpwi 1,29,9
	bne 1,2f
	lis 12,0x800F                   # Practice Mode: the best player of the last match still stands there, but the batter is who he is
	lbz 12,0x8703-0x10000(12)
	cmpwi 1,12,2
	beq 1,4f
	lbz 12,0x3B91(11)               # StatsScreenScores.mvpRosterLoc[2] at 0x80353B91: -1 until the match ends
	extsb 12,12
	li 0,0
	cmpwi 1,12,0
	bge 1,3f
	lbz 12,0x3B92(11)
	extsb 12,12
	li 0,0x5A0
	cmpwi 1,12,0
	blt 1,4f                        # match still running: the ordinary batter, the row is right
3:	mulli 12,12,0xA0
	add 9,6,0
	add 9,9,12
	b 4f
1:	lis 12,0x800F                   # g_d_GameSettings.humanTeamNumber 0x800E8730
	lbz 12,0x8730-0x10000(12)
	ori 0,11,0x30A9                 # Static_Stats_Tables.capLocationInOrder 0x803530A9
	add 11,0,12
	lbz 11,0(11)
	mulli 12,12,0x5A0
	mulli 11,11,0xA0
	add 9,6,12
	add 9,9,11
4:	subfic 0,29,9                   # r0 was live: 1 if this is actor 9
	cntlzw 0,0
	srwi 0,0,5
2:	lbz 11,6(9)
	cmplwi 1,11,0
	beq 1,5f
	cmplwi 1,11,N
	bgt 1,5f
	lha 12,0x24(9)
	cmpw 1,12,5
	bne 1,5f
	addi 5,11,K
	table 12,9                      # inside a menu function the row can hold a stand-in ID (page.c): record the base ID
	mulli 9,11,IROW
	add 12,12,9
	lbz 12,ITAB-IROW+3(12)
	stb 12,0x252(31)
5:	stb 5,0x253(31)

;@ 0x800A70DC  ARAMTransfer: swap in custom file entries
	lis 7,0x8010
	subi 7,7,0x10000-0x8F78         # CharacterFiles + 96 * 304
	subf 8,7,3
	cmplwi 8,N*FROW
	li 0,FTAB
	blt 1f
	subi 7,7,0x8F78-0x8198          # CharacterHandFiles + 96 * 96
	subf 8,7,3
	cmplwi 8,N*HROW
	li 0,HTAB
	bge 2f
1:	table 7,11
	add 3,7,8
	add 3,3,0
2:	stwu 1,-0x30(1)

;@ 0x80021D94  loadCharacterHandItem: custom hands always come from the disc
	rlwinm. 0,0,0,30,30
	cmpwi 1,26,54
	blt 1,1f
	cmpw 0,0
1:	nop

;@ 0x80021C28  fn_80021BBC: so does the menu pose bank
	rlwinm. 0,0,0,30,30
	cmpwi 1,30,54
	blt 1,1f
	cmpw 0,0
1:	nop

;@ 0x8001A40C  fn_8001A3FC start: this match's buffers must fit every custom character in it
	mr 31,3                         # the replaced instruction
	table 12,11
	addi 11,12,ITAB                 # info row
# Practice Mode (2) makes its buffers before anybody is chosen, for the biggest file of all original characters. So one of them, number 52, who
# never plays there, lends his entries: they get the biggest sizes of all new characters. Hands: the entries of Mario. His and their own sizes
# are kept in the first info row, with a mark that no character has.
	cmpwi 3,2
	bne 9f
	li 0,LENT
	stw 0,4(11)
	lis 7,0x800F
	addi 7,7,0x1D7C+52*FROW
	addi 10,12,FTAB+4
	largest 0,FROW,8                # body
	largest 4*16,FROW,12            # field
	largest 10*16,FROW,16           # batting, running and pitching in Practice Mode
	largest 11*16,FROW,20
	largest 18*16,FROW,24
	lis 7,0x800F
	addi 7,7,0x5D9C
	addi 10,12,HTAB+4
	largest 0*16,HROW,28
	largest 1*16,HROW,32
	largest 2*16,HROW,36
	largest 3*16,HROW,40
	largest 4*16,HROW,44
	largest 5*16,HROW,48
	b 10f
9:
	addi 10,12,FTAB+4               # its file sizes
	addi 9,12,HTAB+4                # its hand sizes
	li 8,1                          # mark
1:	li 0,0                          # is this character on either team?
	stw 0,4(11)
	lis 7,0x8035
	ori 7,7,0x3BE6
	li 6,18
	mtctr 6
2:	lbz 0,0(7)
	cmpw 0,8
	beq 3f
	addi 7,7,0xA0
	bdnz 2b
	b 8f
3:	stw 8,4(11)
	lwz 0,0(11)                     # base ID
	mulli 7,0,FROW
	addis 7,7,0x800F
	addi 7,7,0x1D7C                 # base character's file sizes (r7)
	mulli 6,0,HROW
	addis 6,6,0x800F
	addi 6,6,0x5D9C                 # and hand sizes (r6)
	li 0,7
	mtctr 0
	li 5,0
	addi 4,11,8
4:	lwzx 0,7,5                      # tracks 0-6: keep the stock size, then raise it if ours is bigger
	stw 0,0(4)
	lwzx 3,10,5
	clrlwi 3,3,4
	clrlwi 0,0,4
	cmplw 3,0
	ble 5f
	stwx 3,7,5
5:	addi 5,5,16
	addi 4,4,4
	bdnz 4b
	li 0,6
	mtctr 0
	li 5,0
6:	lwzx 0,6,5
	stw 0,0(4)
	lwzx 3,9,5
	clrlwi 3,3,4
	clrlwi 0,0,4
	cmplw 3,0
	ble 7f
	stwx 3,6,5
7:	addi 5,5,16
	addi 4,4,4
	bdnz 6b
8:	addi 11,11,IROW
	addi 10,10,FROW
	addi 9,9,HROW
	addi 8,8,1
	cmpwi 8,N
	ble 1b
10:	mr 3,31

;@ 0x8001A69C  fn_8001A3FC end: put the stock sizes back, last character first
	table 12,11
	lwz 0,ITAB+4(12)
	cmpwi 0,LENT
	bne 5f
	addi 11,12,ITAB+4
	lis 7,0x800F
	addi 7,7,0x1D7C+52*FROW
	giveback 0
	giveback 4*16
	giveback 10*16
	giveback 11*16
	giveback 18*16
	lis 7,0x800F
	addi 7,7,0x5D9C
	giveback 0*16
	giveback 1*16
	giveback 2*16
	giveback 3*16
	giveback 4*16
	giveback 5*16
	li 0,0
	stw 0,ITAB+4(12)
	b 6f
5:	addi 11,12,ITAB+N*IROW
	li 8,N
1:	subi 11,11,IROW
	lwz 0,4(11)
	cmpwi 0,0
	beq 4f
	lwz 0,0(11)
	mulli 7,0,FROW
	addis 7,7,0x800F
	addi 7,7,0x1D7C-16
	mulli 6,0,HROW
	addis 6,6,0x800F
	addi 6,6,0x5D9C-16
	addi 4,11,4
	li 0,7
	mtctr 0
2:	lwzu 0,4(4)
	stwu 0,16(7)
	bdnz 2b
	li 0,6
	mtctr 0
3:	lwzu 0,4(4)
	stwu 0,16(6)
	bdnz 3b
4:	subic. 8,8,1
	bne 1b
6:	lwz 31,0xC(1)                   # the replaced instruction

;@ 0x8001C5D0  loadFielderActors: r3 is the catcher's stock ID. Find his row by position
	cmpwi 3,54
	bge 3f
	lis 5,0x8089                    # g_GameLogic.teamFielding 0x80892994
	lwz 5,0x2994(5)
	mulli 6,5,0x24
	mulli 5,5,0x5A0
	lis 7,0x8035
	ori 7,7,0x4720                  # lineUpInfoStruct
	add 6,6,7
	subi 7,7,0x4720-0x3BE0          # inMemRoster
	add 5,5,7
	li 7,9
1:	lbz 8,2(6)
	cmpwi 8,1
	beq 2f
	addi 6,6,4
	subic. 7,7,1
	bne 1b
	b 3f
2:	lbz 8,0(6)
	mulli 8,8,0xA0
	add 5,5,8
	lha 8,0x24(5)
	lbz 7,6(5)
	cmpw 8,3
	bne 3f
	cmpwi 7,0
	beq 3f
	addi 3,7,K
3:	mulli 4,3,19

;@ 0x8001BA38  AnimateCharacter: after a strikeout or a walk, a new character does not slide
# The game puts the pitcher where he stands, and his clip starts there. But for five frames it still mixes in how far he had come with the pitch, so he
# hopped forward. All clips but those of pitchers and batters are free of that: 0 here. When a clip starts, the game looks at the mark of the one before
# (+0x26C) and copies the new one (+0x26D) afterwards, so both are cleared. Nothing else reads them. r3 actor record, r4 clip.
	li 0,1                          # the replaced instruction
	lbz 5,0x253(3)
	cmplwi 5,K
	ble 1f
	subi 5,4,0x44
	cmplwi 5,1
	bgt 1f
	li 0,0
	stb 0,0x26C(3)
1:	nop

# Special cases for one character's model (neck ties, fading, hidden bones, mirrored bone pairs, hand masks).
# A new character with his own skeleton takes the default case. One with the base's skeleton (file ID above KOWN: a colour variant) keeps the
# base's special cases, and original characters read their own ID as before.
;@ 0x800114A0  model, every frame
	lbz 0,0x253(3)
	cmplwi 1,0,K
	ble 1,2f
	cmplwi 1,0,KOWN
	ble 1,1f
2:	lbz 0,0x252(3)
1:	nop
;@ 0x8001D348  the same, other view
	lbz 0,0x253(3)
	cmplwi 1,0,K
	ble 1,2f
	cmplwi 1,0,KOWN
	ble 1,1f
2:	lbz 0,0x252(3)
1:	nop
;@ 0x80017C38  model setup
	lbz 0,0x253(27)
	cmplwi 1,0,K
	ble 1,2f
	cmplwi 1,0,KOWN
	ble 1,1f
2:	lbz 0,0x252(27)
1:	nop
;@ 0x80017F4C  model setup after a hand change
	lbz 0,0x253(30)
	cmplwi 1,0,K
	ble 1,2f
	cmplwi 1,0,KOWN
	ble 1,1f
2:	lbz 0,0x252(30)
1:	nop
;@ 0x8001FD1C  left-handed mirror
	lbz 0,0x253(3)
	cmplwi 1,0,K
	ble 1,2f
	cmplwi 1,0,KOWN
	ble 1,1f
2:	lbz 0,0x252(3)
1:	nop
;@ 0x80024CA4  fielder hand mask
	lbz 0,0x253(3)
	cmplwi 1,0,K
	ble 1,2f
	cmplwi 1,0,KOWN
	ble 1,1f
2:	lbz 0,0x252(3)
1:	nop
;@ 0x80024CE8  fielder hand mask
	lbz 0,0x253(3)
	cmplwi 1,0,K
	ble 1,2f
	cmplwi 1,0,KOWN
	ble 1,1f
2:	lbz 0,0x252(3)
1:	nop

# game.rel: places that hand a roster row's character to the loaders
;@ 0x806B41C0 if 0x806B41BC 0x7C630214 was 0xA8630024  loadPitcherActor (the test before it is still needed after it)
	lbz 4,6(3)
	lha 3,0x24(3)
	cmplwi 1,4,0
	beq 1,1f
	addi 3,4,K
1:	nop
;@ 0x806534BC if 0x806534B8 0x7C630214 was 0xA8630024  someAnimationIndFunction: the batter
	lbz 5,6(3)
	lha 3,0x24(3)
	cmplwi 1,5,0
	beq 1,1f
	addi 3,5,K
1:	nop
;@ 0x806AACE0 if 0x806AACDC 0x7CA50214 was 0xA8050024  the next batter's swing bank
	lbz 6,6(5)
	lha 0,0x24(5)
	cmplwi 1,6,0
	beq 1,1f
	addi 0,6,K
1:	nop
;@ 0x806AADD8 if 0x806AADD4 0x7C840214 was 0xA8040024  the next batter's body
	lbz 5,6(4)
	lha 0,0x24(4)
	cmplwi 1,5,0
	beq 1,1f
	addi 0,5,K
1:	nop
;@ 0x806AABF4 if 0x806AABFC 0xB004009E was 0xA80500E2  the batter once he runs
	lha 0,0xE2(5)
	lha 6,0xE0(5)                   # g_Runners[0].rosterID
	cmpwi 1,6,0
	blt 1,1f
	lwz 7,4(31)                     # teamBatting
	mulli 7,7,0x5A0
	mulli 6,6,0xA0
	add 7,7,6
	addis 7,7,0x8035
	lbz 7,0x3BE6(7)
	cmplwi 1,7,0
	beq 1,1f
	addi 0,7,K
1:	nop
;@ 0x806ECD84 if 0x806ECD80 0x7C630214 was 0xA8630024  a new catcher from the pause menu
	lbz 5,6(3)
	lha 3,0x24(3)
	cmplwi 1,5,0
	beq 1,1f
	addi 3,5,K
1:	nop
;@ 0x806EE600 if 0x806EE5FC 0x7C630214 was 0xA8630024  the same, other menu
	lbz 5,6(3)
	lha 3,0x24(3)
	cmplwi 1,5,0
	beq 1,1f
	addi 3,5,K
1:	nop
# The captain's star scene swaps the captain's fielder for the scene model: compare file IDs, so a DK as captain never swaps a new character on his place.
;@ 0x806AA60C if 0x806AA610 0x7C630774 was 0x88630252
	lbz 3,0x253(3)
