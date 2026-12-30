# The sounds of the stadiums with hazards. It belongs to pages.s, which has no room left, and stands in another task for the memory card that
# the game never starts.
#
# Each of these stadiums has a sound file of its own: that of Mario Stadium with the sounds of its hazards behind it. So sound memory holds
# only what this one stadium needs. pages.s, on_file, comes here with every file that is not a stadium and not its moving things.

# ---- a file is loaded. r3 = its entry, r9 = the chosen stadium's file, r11 = where the wanted one stands on the disc. Free: r0, r10, r12
	.global on_noise
on_noise:
	lis 12,noise@ha
	addi 12,12,noise@l
	lwz 10,0(12)
	cmpw 10,11
	bne 9f
	slwi 10,9,4
	add 12,12,10
	lwz 10,noises-noise-16+8(12)
	cmpwi 10,0
	beq 9f                          # it has no sounds of its own
	addi 24,12,noises-noise-16
9:	b back_file

	.balign 4
	.global fill
fill:	# the rest is for the program
noise:	.long 0                         # where the sounds of Mario Stadium stand on the disc
noises:	.space 16*16                    # the sound file of each stadium's file
	.global end
end:
