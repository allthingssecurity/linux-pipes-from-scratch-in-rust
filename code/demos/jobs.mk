# make -j4 -f jobs.mk        one job, which runs `conduit job plain`
# make -j4 -f jobs.mk marked the same, but the recipe starts with +, which
#                            tells make that it runs a tool that uses the
#                            jobserver: make then passes the pipe's doors on
plain:
	@conduit job plain
marked:
	+@conduit job marked
.PHONY: plain marked
