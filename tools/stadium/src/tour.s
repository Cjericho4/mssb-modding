# Camera tour for "See it in the game". USA disc, revision 0. It moves the camera and hides the score display.
# It never touches the ball, the players or the rules, and it only runs in the editor's own throwaway game.
# C2 at 0x80052968 (graphics_relatedToVsScreen in main.dol), which builds the camera once per drawn frame.
# `live.rs` holds the assembled words, fills in the numbers and appends the views. Rebuild with `sh src/tour.sh`.
# One view is 8 words: flags (1 = use this camera, 2 = hide the score display), eye x y z, target x y z, zoom.
	stwu 1,-0x20(1)
	mflr 0
	stw 0,0x24(1)
	stw 31,0x1C(1)
	bl 1f
count:	.long 0                         # +0  frames spent in the current view
index:	.long 0                         # +4  current view
views:	.long 0                         # +8  number of views, filled in by the editor
settle:	.long 0                         # +12 frames before a view is announced, filled in by the editor
hold:	.long 0                         # +16 frames per view, filled in by the editor
1:	mflr 31
	lis 3,0x800F                    # is the match module loaded?
	lhz 0,-0x7884(3)                # 0x800E877C
	cmpwi 0,5
	bne 9f
	lis 3,0x8089                    # has the match started? EventTriggers_GameHasStarted
	lbz 0,0x2AB5(3)
	cmpwi 0,0
	beq 9f
	lwz 4,4(31)
	lwz 5,8(31)
	cmpw 4,5
	bgt 9f                          # finished
	blt 2f
	addi 0,4,1                      # one past the last view: say so once
	stw 0,4(31)
	b 5f
2:	lwz 6,0(31)
	lwz 0,-0x7EC0(13)               # scissorMode: 2 while the game splits the screen for a duel
	cmpwi 0,1
	beq 8f
	cmpwi 6,0                       # take the view back and start it again afterwards
	beq 9f
	li 6,0
	stw 6,0(31)
	oris 4,4,0x5042
	b 10f
8:	addi 6,6,1
	lwz 5,16(31)
	cmpw 6,5
	blt 3f
	li 6,0                          # on to the next view
	addi 0,4,1
	stw 0,4(31)
3:	stw 6,0(31)
	slwi 5,4,5                      # r5 = this view
	add 5,5,31
	addi 5,5,VIEWS
	lwz 7,0(5)
	andi. 0,7,1
	beq 4f
	lis 8,0x803C                    # cameras[0] at 0x803C639C: eye +0x70, target +0x88, zoom +0xA4
	ori 8,8,0x639C
	lwz 0,4(5)
	stw 0,0x70(8)
	lwz 0,8(5)
	stw 0,0x74(8)
	lwz 0,12(5)
	stw 0,0x78(8)
	lwz 0,16(5)
	stw 0,0x7C(8)
	lwz 0,20(5)
	stw 0,0x80(8)
	lwz 0,24(5)
	stw 0,0x84(8)
	lwz 0,28(5)
	stw 0,0xA4(8)
4:	andi. 0,7,2                     # score display: fn_800B2240 draws every flat picture list
	lis 9,0x4BFD                    # bl GXCallDisplayList, the instruction that is there
	ori 9,9,0xDAFD
	beq 6f
	lis 9,0x6000                    # nop: the drawing state is still set up for what follows
6:	lis 8,0x800B
	ori 8,8,0x24BC
	lwz 0,0(8)
	cmpw 0,9
	beq 7f
	stw 9,0(8)
	dcbst 0,8
	sync
	icbi 0,8
	isync
7:	lwz 0,12(31)
	cmpw 6,0
	bne 9f
5:	oris 4,4,0x5041                 # tell the editor: Rio logs writes to an address where no hardware is
10:	lis 3,0xCC00
	stw 4,0x7ABC(3)
9:	lwz 0,0x24(1)
	mtlr 0
	lwz 31,0x1C(1)
	addi 1,1,0x20
	stwu 1,-0x30(1)                 # the replaced instruction
	b 11f                           # over the views to the end of the code
	.set VIEWS,. - count
11:
