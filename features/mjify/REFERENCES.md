# MJify references

The idle takeover's datamosh (design spec section 8.4) is built from how a video codec decides each macroblock, and from
the look of video art that removed the codec's keyframes. Ideas and measurements only (SR2): no code, footage or
pictures came from any of these.

- [Datamoshing, Wikipedia](https://en.wikipedia.org/wiki/Datamoshing): took the mechanism. With the keyframe gone, a
  clip's motion vectors and residuals are applied to the wrong picture, so the old picture is dragged along by the new
  motion and only the parts the encoder sends fresh show the new frame. The takeover's MJified frame is that wrong
  picture and the scrolled page is the motion.
- [Takeshi Murata, Monster Movie (2005), Electronic Arts Intermix](https://www.eai.org/titles/monster-movie): took the
  look to aim for. Still areas hold the stale image while moving ones melt and smear in blocks. That is why a flat part
  of the page keeps the face and a part that changes carries it along with the change drawn over it.
- [ITU-T H.264](https://www.itu.int/rec/T-REC-H.264): took the encoder's three choices per 16 x 16 macroblock (skip,
  predict from the last frame plus a residual, or code it fresh) and the block size, as the skip, carry and reset modes
  of `idle/mosh-plan.ts`.
