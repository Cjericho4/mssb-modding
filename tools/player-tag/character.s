# Every character on its own: one code for every game, no lineup needed.
# C2 at 0x80017814 (fn_80017814 entry), the same place as the three player tag codes, so never two of them together.
# Stock US disc, Rio 2.3.0. In: r3 = model record (r4-r6 are live arguments). Uses r0, r7-r12, ctr, cr0.
#
# Many characters share pictures in the game: all Toads the same trim, Luigi and Baby Luigi the same bat. Rio names a picture after its bytes,
# so one texture pack cannot tell them apart. When a model is loaded, this code writes the character's number into the lowest color bits of
# the first two color blocks of each picture that is shared (at most 12 of 255 in one color, over 8 x 4 pixels). Pictures that nobody shares stay
# as they are and keep their names.
#
# The number: bits 0-2 go to bits 0, 5, 6 of the block's second color, bits 3-5 to the same bits of its first color. The second block gets the
# opposite bits, which tells the mark from the player tags. The lowest red bit keeps the two colors in their order, because the order says how
# the block is drawn. Any failed check leaves the pictures as they came off the disc.
	lis 9,0x800E                # g_d_GameSettings.GameModeSelected must be 0 (exhibition)
	ori 9,9,0x8703
	lbz 0,0(9)
	cmpwi 0,0
	bne 9f
	lbz 0,0x259(3)              # variant: 0 = low detail, 1 = high detail (batter, MVP)
	cmpwi 0,0
	beq 1f
	lbz 0,0x254(3)
	cmpwi 0,9
	bne 9f                      # other high-detail requests carry no usable identity
1:	lbz 7,0x252(3)              # the character
	cmplwi 7,53
	bgt 9f
	lis 9,0x8035                # inMemRoster[0..17].stats.CharID: he must be in this game
	ori 9,9,0x3C04
	li 0,18
	mtctr 0
2:	lha 0,0(9)
	cmpw 0,7
	beq 3f
	addi 9,9,0xA0
	bdnz 2b
	b 9f
3:	lwz 8,8(3)                  # the model file
	cmplwi 8,0
	beq 9f
	lwz 9,0(8)                  # its picture archive always begins at 0x20
	cmplwi 9,0x20
	bne 9f
	add 9,8,9
	lhz 10,0(9)
	cmplwi 10,1
	blt 9f
	cmplwi 10,35
	bgt 9f
	mtctr 10
	mflr 0
	bl 4f
	.long 0x000000F1	# 0 Mario
	.long 0x000002F8	# 1 Luigi
	.long 0x00000219	# 2 Donkey Kong
	.long 0x02780001	# 3 Diddy Kong
	.long 0x00000831	# 4 Peach
	.long 0x000002E1	# 5 Daisy
	.long 0x00000090	# 6 Yoshi
	.long 0x03C02001	# 7 Baby Mario
	.long 0x047C0200	# 8 Baby Luigi
	.long 0x000000E2	# 9 Bowser
	.long 0x000003A1	# 10 Wario
	.long 0x00000247	# 11 Waluigi
	.long 0x000FFFFF	# 12 Green Koopa
	.long 0x000FEBFD	# 13 Red Toad
	.long 0x00000832	# 14 Boo
	.long 0x00EE003D	# 15 Toadette
	.long 0x0000004D	# 16 Red Shy Guy
	.long 0x00000021	# 17 Birdo
	.long 0x000003C0	# 18 Monty Mole
	.long 0x000001D3	# 19 Bowser Jr.
	.long 0x001FFFFF	# 20 Red Paratroopa
	.long 0x000003FE	# 21 Blue Pianta
	.long 0x000003FE	# 22 Red Pianta
	.long 0x000003FE	# 23 Yellow Pianta
	.long 0x0000001F	# 24 Blue Noki
	.long 0x0000001F	# 25 Red Noki
	.long 0x0000001F	# 26 Green Noki
	.long 0xF3EDFAFF	# 27 Hammer Bro
	.long 0x02480603	# 28 Toadsworth
	.long 0x000FEBFD	# 29 Blue Toad
	.long 0x000FEBFD	# 30 Yellow Toad
	.long 0x000FEBFD	# 31 Green Toad
	.long 0x000FEBFD	# 32 Purple Toad
	.long 0x0001EDF7	# 33 Blue Magikoopa
	.long 0x0001EDF7	# 34 Red Magikoopa
	.long 0x0001EDF7	# 35 Green Magikoopa
	.long 0x0001EDF7	# 36 Yellow Magikoopa
	.long 0x00000345	# 37 King Boo
	.long 0x00000000	# 38 Petey Piranha
	.long 0x018000E5	# 39 Dixie Kong
	.long 0x00007FFF	# 40 Goomba
	.long 0x00007FFF	# 41 Paragoomba
	.long 0x000FFFFF	# 42 Red Koopa
	.long 0x001FFFFF	# 43 Green Paratroopa
	.long 0x0000004D	# 44 Blue Shy Guy
	.long 0x0000004D	# 45 Yellow Shy Guy
	.long 0x0000004D	# 46 Green Shy Guy
	.long 0x0000004D	# 47 Black Shy Guy
	.long 0x000000BF	# 48 Gray Dry Bones
	.long 0x000000BF	# 49 Green Dry Bones
	.long 0x0000011F	# 50 Red Dry Bones
	.long 0x000000BF	# 51 Blue Dry Bones
	.long 0xF3EDFAFF	# 52 Fire Bro
	.long 0xF3EDFAFF	# 53 Boomerang Bro
4:	mflr 8
	mtlr 0
	slwi 10,7,2
	lwzx 8,8,10                 # one bit for each picture, the lowest is picture 0
	clrlwi 10,7,31              # the number, spread over the free color bits
	rlwimi 10,7,4,25,26
	rlwimi 10,7,13,15,15
	rlwimi 10,7,17,9,10
	addi 11,9,4
5:	andi. 0,8,1
	srawi 8,8,1                 # after 32 pictures the top bit goes on (only the Bros have more)
	beq 7f
	lwz 0,0x14(11)              # CMPR pictures only: every shared one is
	cmpwi 0,14
	bne 7f
	lwz 12,0(11)
	cmplwi 12,0x40
	blt 7f
	andi. 0,12,31
	bne 7f
	add 12,12,9
6:	lwz 0,0(12)
	rotlwi 7,0,16
	cmplw 0,7                   # first color larger than the second?
	lis 7,0x0861
	ori 7,7,0x0861
	andc 0,0,7
	or 0,0,10
	ble 8f
	oris 0,0,0x0800
	b 0f
8:	ori 0,0,0x0800
0:	stw 0,0(12)
	xoris 10,10,0x0061          # the second block takes the opposite bits, and then back
	xori 10,10,0x0061
	addi 12,12,8
	andi. 0,12,8
	bne 6b
7:	addi 11,11,0x20
	bdnz 5b
9:	stwu 1,-0x30(1)
