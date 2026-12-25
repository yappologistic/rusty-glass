#!/bin/sh
# Mesa's lavapipe paints on the calling thread with 0:
# https://docs.mesa3d.org/envvars.html#envvar-LP_NUM_THREADS
echo "LP_NUM_THREADS=${LP_NUM_THREADS:-0}" >>"$NEXTEST_ENV"
