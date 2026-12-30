# The extra pages of "Select Ball Park": up to ten stadiums of Super Sluggers behind the six of the game.
#
# A stadium of a new page is played as Mario Stadium in the day (stadium 0), with other files. Which one it is stands in CHOICE, a byte of
# the game's settings that the game itself never uses: 0 = none, the game is untouched; 1 to 16 = the file with this number. A stadium that
# has a night has two of them. Only an exhibition game in stadium 0 in the day looks at it. So demos, challenge mode, minigames, Toy Field
# and practice always get their own.
#
# Y changes all pages between day and night (loader/menu shows which one it is, and has X for the hazards). On the first page only Mario Stadium has a night: the game has it for its minigames, and plays a
# normal match in it if VARIANT is 1. Rio's code "Nighttime Mario Stadium" does the same.
#
# Seven places of main.dol are hooked. None of them is used by the loader or by Rio's own codes:
#   on_code   every step of the menu goes through here: chosen, cursor moved
#   on_frame  once per frame, between reading the controllers and the game's tasks: up, down and Y, and the pictures of a page
#   on_file   every file that the game loads: other entries for the stadium, its moving things and its sounds. on_things sets up its hazards
#   on_music  every stream that the game opens: the right part of the music file of Mario Stadium
#   on_play   the game starts a stream that it has opened: the same once more
#   on_lights a match gets its lights: at night those of Mario Stadium in the minigames
#
# This code stands in a task for the memory card that the game never starts. The program puts it there and fills the tables at the end.

	.set CHOICE,0x57                # in the settings
	.set MODE,7                     # 0 = exhibition
	.set STADIUM,9
	.set VARIANT,10                 # 0 = day, 1 = the one of the minigames, for Mario Stadium the night
	.set PLAYERS,0x50               # which controllers play
	.set MENU,0x80                  # the menu's own state: step (4 = running), screen, state of the screen
	.set RUNNING,4                  # the step of the menu
	.set PARKS,0xC                  # screens: Select Ball Park
	.set RULES,0xD                  # the game settings behind it
	.set START,5                    # the main menu

	.set PROCESS,0x5D               # in the steps of the menu: the movement that is running
	.set LOCKED,0x55                # two bytes: the buttons of a side do nothing
	.set DONE,0xD5D                 # also from there, the disc reader: 1 = nothing is being read
	.set READING,0xD64              # the entry that was read last
	.set FREE,0x11EC                # where free memory starts, 0x803C789C

	# in the menu's file, the pictures of the six stadiums are the first 43
	.set PLACES,10                  # at most
	.set LOADS,0x807C20B0           # in game.rel: what sets up the things of stadium 0
	.set BLOCK,0xF60                # they stand together, from here
	.set BLOCK_SIZE,0x7D900-0xF60   # to the first of the second and third previews
	.set STEP,500                   # KB from the pictures of one page to those of the next on the disc
	.set VIEW,0x10300               # size of a preview
	.set FIRST_VIEW,0x1C700
	.set SECOND_VIEWS,0x7D900

# ---- a step of the menu. r3 = side, r4 = step. Free: r0, r5 to r12
	.global on_code
on_code:
	lis 12,vars@ha
	addi 12,12,vars@l
	lbz 6,page-vars(12)
	lis 5,0x800F
	subi 5,5,0x7904                 # the settings, 0x800E86FC
	lis 7,0x8075
	lwz 8,0x0C34(7)                 # the cursor, 0 to 5
	cmpwi 4,0x25
	beq 5f
	cmpwi 4,0x28
	bne 9f
	# the cursor has moved. A page may have empty places at its end
	cmpwi 6,0
	beq 3f
	lbz 9,count-vars(12)
	mulli 10,6,6
	subi 10,10,6
	subf 9,10,9                     # stadiums from this page on
	cmpw 8,9
	blt 3f
	lis 10,0x803D
	lbz 10,-0x4328(10)              # 0x803CBCD8: R is rolling
	cmpwi 10,0
	beq 2f
1:	subf 8,9,8                      # rolling: any other place
	cmpw 8,9
	bge 1b
	b 3f
2:	lbz 10,last-vars(12)            # left from the first place: the last one. Else right past the last one: the first
	cmpwi 8,5
	li 8,0
	bne 3f
	cmpwi 10,0
	bne 3f
	subi 8,9,1
3:	stw 8,0x0C34(7)
	stb 8,last-vars(12)
	b 9f
	# chosen
5:	li 9,0
	lbz 7,night-vars(12)
	cmpwi 6,0
	bne 6f
	cmpwi 7,0                       # the page of the game: in the day, VARIANT stays as Rio's option may have set it
	beq 7f
	lbz 0,STADIUM(5)
	cmpwi 0,0
	bne 7f
	stb 7,VARIANT(5)
	b 7f
6:	sth 9,STADIUM(5)                # and VARIANT
	mulli 9,6,6
	subi 9,9,6
	add 9,9,8                       # the place, from 0
	mulli 7,7,PLACES
	add 9,9,7
	addi 7,12,places-vars
	lbzx 9,7,9
7:	stb 9,CHOICE(5)
9:	stwu 1,-16(1)                   # the replaced instruction
	b back_code

# ---- r9 = CHOICE. "Equal" if it does not count: none, or another mode, stadium or time of day. Uses r10
choice:	lis 10,0x800F
	subi 10,10,0x7904
	lbz 9,CHOICE(10)
	lwz 10,MODE(10)                 # the bytes 7, 8, 9 and 10: all but the second must be 0
	cmpwi 1,9,0
	rlwinm. 10,10,0,16,7
	crorc 2,6,2
	blr

# ---- a file is loaded. r3 = its entry. Free: r0, r9 to r12. The game has saved lr
	.global on_file
on_file:
	mr 24,3                         # the replaced instruction
	bl choice
	beq 9f
	lis 12,tables@ha
	addi 12,12,tables@l
	lwz 11,8(3)                     # where it stands on the disc
	lwz 10,park-tables(12)
	cmpw 10,11
	bne 1f
	slwi 9,9,4
	add 24,12,9                     # entry 1 to 16
	b 9f
1:	lwz 10,things-tables(12)
	cmpw 10,11
	bne on_noise                    # things.s: perhaps its sounds
	mr 24,12                        # entry 0
	lis 11,LOADS@ha
	lis 10,on_mario@ha              # what the game does with the things of Mario Stadium
	addi 10,10,on_mario@l
	slwi 9,9,4
	add 9,9,12
	addi 9,9,hazards-tables-16
	lwz 12,8(9)
	cmpwi 12,0
	beq 2f
	mr 24,9                         # a stadium with hazards of its own: they bring the code along
	lis 10,on_things@ha
	addi 10,10,on_things@l
2:	stw 10,LOADS@l(11)
9:	b back_file

# ---- the things of a stadium are here, with hazards. r3 = the file. Its first part is code for an address that nobody knew before:
# start, number of places to change, what kind of stadium, size of the code; the places: number and kind, value; the code
	.global on_things
on_things:
	stwu 1,-32(1)
	mflr 0
	stw 0,36(1)
	stmw 28,16(1)
	mr 31,3
	lwz 30,0(31)
	add 30,31,30
	lwz 4,4(30)
	addi 5,30,12
	slwi 29,4,3
	add 29,29,30
	addi 29,29,16                   # the code
	mtctr 4
1:	lwzu 6,4(5)
	lwzu 7,4(5)
	rlwinm 8,6,0,4,31
	add 8,29,8
	srwi 6,6,28
	cmpwi 6,3
	beq 4f
	add 7,29,7
	cmpwi 6,0
	bne 2f
	stw 7,0(8)                      # 0: the whole address
	b 5f
2:	cmpwi 6,1
	beq 3f
	addis 7,7,1                     # 2: its upper half, for a lower half with a sign
	subi 7,7,0x8000
	srwi 7,7,16
3:	sth 7,0(8)                      # 1: the lower half
	b 5f
4:	lwz 9,0(8)                      # 3: a branch to the game
	subf 7,8,7
	rlwinm 7,7,0,6,29
	rlwinm 9,9,0,30,5
	or 7,7,9
	stw 7,0(8)
5:	bdnz 1b
	mr 3,29
	lwz 4,12(30)
	bl DCFlushRange
	mr 3,29
	lwz 4,12(30)
	bl ICInvalidateRange
	lwz 0,0(30)
	add 0,29,0
	mtctr 0
	mr 3,31
	lwz 4,8(30)
	bctrl
	lmw 28,16(1)
	lwz 0,36(1)
	mtlr 0
	addi 1,1,32
	blr

# ---- a stream is opened. r25 = its description, r31 = the stream. Free: r0, r3 to r12. The game has saved lr
	.global on_music
on_music:
	stw 29,0x718(30)                # the replaced instruction
	lis 3,0x800F
	subi 3,3,0x784C                 # 0x800E87B4: the music of Mario Stadium
	cmpw 3,25
	bne 9f
	bl choice
	bne 1f
	li 9,0                          # the game's own piece. The file is longer than that now, so it needs its length as well
1:	lis 12,tunes@ha
	addi 12,12,tunes@l
	lbzx 9,12,9
	lis 12,music@ha
	lwz 4,music@l(12)               # every piece is as long as the game's own, which comes first
	mullw 9,9,4
	lwz 5,0x40(31)                  # where the file starts on the disc
	stw 5,start@l(12)
	add 5,5,9
	stw 5,0x40(31)
	stw 4,0x44(31)
9:	b back_music

# ---- a stream starts. r3 = its description, r4 to r6 = the rest for the replaced call. Free: r0, r7 to r12
# After a match the game keeps the piece of its stadium, and starts it again if the next match has the same one. For the game all new
# stadiums are Mario Stadium, so it would play the music of the last one.
	.global on_play
on_play:
	lis 12,0x8035
	subi 12,12,0x1B78               # 0x8034E488: the piece of Mario Stadium
	cmpw 3,12
	bne 9f
	lis 12,music@ha
	lwz 8,start@l(12)
	cmpwi 8,0
	beq 9f                          # not opened by on_music
	mflr 11
	bl choice
	mtlr 11
	bne 1f
	li 9,0
1:	addi 7,12,music@l
	addi 7,7,tunes-music
	lbzx 9,7,9
	lwz 7,music@l(12)
	mullw 9,9,7
	add 8,8,9
	stw 8,0x30(3)
9:	b DVDPrepareStreamAsync

# ---- the row of the lights. r3 = the settings, which the replaced instruction reads. Free: r0, r4 to r12. The game has saved lr.
# Two places call it: one when the stadium is loaded, one when the match starts. They want the row in r7 and in r6
	.global on_lights
on_lights:
	mflr 11
	lbz 7,STADIUM(3)
	bl choice
	beq 1f
	lis 12,lights@ha
	addi 12,12,lights@l
	lbzx 7,12,9
	b 2f
1:	cmpwi 10,1                      # an exhibition game in Mario Stadium with VARIANT 1
	bne 2f
	li 7,7
2:	mr 6,7
	mtlr 11
	blr

# ---- once per frame
	.global on_frame
on_frame:
	stwu 1,-64(1)
	mflr 0
	stw 0,68(1)
	stmw 24,24(1)
	stw 3,8(1)
	lis 31,vars@ha
	addi 31,31,vars@l
	lis 30,0x800F
	subi 30,30,0x7904               # the settings
	lis 29,0x803C
	addi 29,29,0x66B0               # the steps of the menu
	lwz 5,MENU(30)
	xoris 5,5,RUNNING
	cmplwi 5,START
	bne 1f
	li 0,0
	stb 0,CHOICE(30)                # the main menu: nothing of the last game stays
	b leave
1:	cmplwi 7,5,PARKS                # cr7: equal = Select Ball Park
	beq 7,2f
	cmplwi 5,RULES
	bne leave
2:	lbz 0,MODE(30)
	cmpwi 0,0
	bne leave
	# the list of the menu's pictures: the file with the tag 6
	lis 5,0x8024
	subi 5,5,0x2942                 # tags, 0x8023D6C0, minus one step
	lis 6,0x803C
	addi 6,6,0x4BD8                 # files, 0x803C4BE0 + 0x34, minus one step
	li 0,20
	mtctr 0
3:	lhau 0,2(5)
	lwzu 27,0x3C(6)
	cmpwi 0,6
	beq 4f
	bdnz 3b
	b leave
4:	addi 26,27,4                    # r27 = the list, r26 = its first row: pixels, palette, 32 bytes a row
	lwz 0,31*32(26)
	addis 5,27,SECOND_VIEWS@ha
	addi 5,5,SECOND_VIEWS@l
	lbz 25,page-vars(31)            # r25 = the page
	cmplw 0,5
	blt 5f
	li 25,0                         # a new copy of the file: the first page, in the day
	stb 25,page-vars(31)
	stb 25,night-vars(31)
5:	# Bowser's Castle may still be locked. That must not hold for the sixth place of a new page
	lis 5,0x8036
	addi 5,5,0x1C15
	lbz 0,0(5)
	bne 7,6f
	cmpwi 25,0
	beq 6f
	cmpwi 0,0
	bne 7f
	li 0,2
	stb 0,0(5)
	b 7f
6:	cmpwi 0,2
	bne 7f
	li 0,0
	stb 0,0(5)
7:	bne 7,leave                     # the rest is for Select Ball Park

	lbz 0,DONE(29)
	cmpwi 0,1
	bne leave                       # the disc is still busy
	lbz 4,loading-vars(31)
	cmpwi 4,0
	beq wait
	# the pictures of a page are here. Behind those of all days come those of all nights
	subi 25,4,1
	addi 3,31,pages-vars
	lwz 0,READING(29)
	cmpw 0,3
	bne load                        # something else was read instead: once more
	lbz 5,pages_last-vars(31)
	li 28,0
	cmpw 25,5
	ble 1f
	li 28,1
	subf 25,5,25
	subi 25,25,1
1:
	addi 3,27,BLOCK
	lwz 4,scratch-vars(31)
	lis 5,BLOCK_SIZE@ha
	addi 5,5,BLOCK_SIZE@l
	bl memcpy
	addi 3,27,BLOCK
	lis 4,BLOCK_SIZE@ha
	addi 4,4,BLOCK_SIZE@l
	bl DCFlushRange
	# a new page has one preview for each stadium instead of three
	addi 5,26,30*32
	addi 6,31,owners-vars-1
	li 7,-1
	li 9,12
	mtctr 9
2:	addi 7,7,1
	lbzu 8,1(6)
	addis 9,27,FIRST_VIEW@ha
	addi 9,9,FIRST_VIEW@l
	cmpwi 25,0
	bne 3f
	cmpwi 28,0
	beq 4f
	cmpwi 8,0
	beq 3f                          # and so has the game's Mario Stadium at night
4:	mr 8,7
	addis 9,27,SECOND_VIEWS@ha
	addi 9,9,SECOND_VIEWS@l
3:	mulli 8,8,VIEW>>8
	slwi 8,8,8
	add 9,9,8
	stwu 9,32(5)
	bdnz 2b
	li 0,0
	stb 25,page-vars(31)
	stb 28,night-vars(31)
	stb 0,loading-vars(31)
	sth 0,LOCKED(29)
	# the cursor must not stand on an empty place
	cmpwi 25,0
	beq leave
	lbz 5,count-vars(31)
	mulli 6,25,6
	subi 6,6,5
	subf 5,6,5                      # the last place
	lis 7,0x8075
	lwz 8,0x0C34(7)
	stb 8,last-vars(31)
	cmpw 8,5
	ble leave
	stw 5,0x0C34(7)
	li 3,0
	li 4,0x28
	bl updateCharacterSelectProcessCode
	b leave

wait:	# for a button, while nothing moves
	lhz 0,MENU+4(30)
	cmpwi 0,2
	bne leave
	lbz 0,PROCESS(29)
	lhz 5,LOCKED(29)
	lis 6,0x803D
	lbz 6,-0x4328(6)                # R is rolling
	or 0,0,5
	or. 0,0,6
	bne leave
	stb 0,VARIANT(30)               # nothing is chosen yet
	li 4,0
	lis 5,0x8035
	addi 5,5,0x3098                 # the controllers of the two sides
	li 6,2
1:	lbz 7,0(5)
	lbz 0,PLAYERS(30)
	cmpw 0,7
	beq 2f
	lbz 0,PLAYERS+1(30)
	cmpw 0,7
	bne 3f
2:	cmplwi 7,3
	bgt 3f
	slwi 7,7,5
	addis 7,7,0x803C
	lhz 7,0x77BA(7)                 # what was pressed now
	or 4,4,7
3:	addi 5,5,1
	subic. 6,6,1
	bne 1b
	lbz 6,pages_last-vars(31)
	lbz 28,night-vars(31)
	lbz 5,nights-vars(31)
	andi. 0,4,0x800                 # Y
	beq 8f
	cmpwi 5,0
	beq 8f
	xori 28,28,1
	b 6f
8:	andi. 0,4,4                     # down
	beq 4f
	addi 25,25,1
	cmpw 25,6
	bgt 7f
	b 6f
4:	andi. 0,4,8                     # up
	beq 5f
	subic. 25,25,1
	bge 6f
	mr 25,6
	b 6f
5:	andi. 0,4,0x200                 # B on a new page: back to the first
	beq leave
	cmpwi 25,0
	beq leave
7:	li 25,0
6:	li 3,0x1B7                      # the sound of the cursor
	lis 4,0x8010
	lbz 4,-0x45C(4)
	li 5,0x3F
	li 6,0
	bl sndFXStartEx
	cmpwi 28,0
	beq 9f
	lbz 5,pages_last-vars(31)
	add 25,25,5
	addi 25,25,1
9:	addi 0,25,1
	stb 0,loading-vars(31)
	li 0,0x101
	sth 0,LOCKED(29)
load:	# into free memory first, so that a page changes at once
	lwz 5,FREE(29)
	addis 5,5,0x10
	rlwinm 4,5,0,0,26
	stw 4,scratch-vars(31)
	mulli 5,25,STEP
	slwi 5,5,10
	lwz 6,first-vars(31)
	add 5,5,6
	addi 3,31,pages-vars
	stw 5,8(3)
	li 5,1
	li 6,0
	bl ARAMTransfer
leave:	lwz 3,8(1)
	li 4,16                         # as at the hooked place
	lmw 24,24(1)
	lwz 0,68(1)
	mtlr 0
	addi 1,1,64
	b initDrawCallbackList

	.balign 4
vars:
page:	.byte 0                         # 0 = the page of the game
loading: .byte 0                        # 1 + the page that is being read
last:	.byte 0                         # where the cursor was
night:	.byte 0                         # 1 = the pages show the night
	.balign 4
scratch: .long 0
start:	.long 0                         # where the music file of Mario Stadium starts on the disc
owners:	.byte 0,1,1,2,3,4,5,0,2,3,4,5   # whose the second and third previews are, in the order of the file
	.balign 4
park:	.long 0x06CFD000                # Mario Stadium in the day
things:	.long 0x07684800                # its sea, boat and palm trees
pages:	.long 0,BLOCK_SIZE,0,BLOCK_SIZE # the entry for them. Not packed
	.global fill
fill:	# the rest is for the program
music:	.long 0                         # length of a piece of music
count:	.byte 0                         # places with a stadium
pages_last: .byte 0                     # new pages
nights:	.byte 0                         # 1 = Y changes to the night
	.balign 4
tables:	.space 17*16                    # the things of Mario Stadium, invisible; then the files of the stadiums
hazards: .space 16*16                   # the moving things of each file, if it has hazards
first:	.long 0                         # the pictures of the game's own page on the disc. Those of the new pages follow, then all at night
places:	.space 2*PLACES                 # which file is in each place, in the day and at night
tunes:	.space 17                       # the piece of music of each file. 0 = the game's own
lights:	.space 17                       # and the row of its lights
	.balign 4
	.global end
end:
