# sourced by the validate/*.sh drivers: run everything on the private display (xdisplay.sh), never the user's.
export DISPLAY=${JA_DISPLAY:-:99}
export SDL_VIDEODRIVER=x11   # Insert #15582: no fallback to the real screen (KMSDRM) when the display is down
export LP_NUM_THREADS=${LP_NUM_THREADS:-4}   # Insert #15671 part 1a: small Mesa llvmpipe pool for test windows (validate/xtest.py)
