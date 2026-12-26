// Lume Retro OS: the "Sharp" picture smoothing in one pass (picture-smoothing D3).
// SPDX-License-Identifier: GPL-2.0-or-later
//
// Each panel pixel gets the colors of the game pixels it covers, weighted by the area it covers.
// Only the seam between two game pixels is mixed, every game pixel keeps the same apparent width,
// and an exact integer scale is the plain (nearest) picture.
//
// The Mali-400 (GA36) computes in the fragment shader with 16-bit floats: a position in a 384 pixel
// wide picture is off by up to 1/8 of a pixel there, far too much for the weight of the mix. So:
// - where the panel pixel is between two game pixels comes from a small repeating wave
//   (lume-sharp-wave.png), read at a varying used as it is, a path that keeps more precision: the
//   texture unit takes the fraction of the position;
// - the colors are read (nearest) at the middle of the nearest even and of the nearest odd game
//   pixel. The 16-bit position is enough for that: it may be off by almost half a game pixel.
//
// lume-sharp-wave.png, 32x32 texels for 2x2 game pixels, x in red and blue, y in green and alpha:
// - red, green: distance to the middle of the nearest even game pixel, 0 to 1 (8 to 248 of 255), in
//   whole steps of 15, so the linear filter reads straight lines;
// - blue, alpha: 1 where the odd game pixel is on the right (below), 0 where it is on the left.
//   It changes in the middle of a game pixel, where only that one counts.
//
// THE SHAPE OF THE VARYINGS MATTERS. Mesa packs the varyings in groups of four and lima copies a
// packed coordinate through a 16-bit register before the lookup. Only a vec2 alone in its slot is
// used as it is. `wave` is alone because it is declared last and the others fill their slots exactly:
// "* one" keeps the compiler from seeing that they are constants and moving them next to it.
// tests/sharp/sharp_test.py checks it in the output of the lima compiler.

#if defined(VERTEX)

#ifdef GL_ES
precision highp float;
#endif

attribute vec4 VertexCoord;
attribute vec4 TexCoord;

uniform mat4 MVPMatrix;
uniform vec2 InputSize;
uniform vec2 OutputSize;
uniform vec2 TextureSize;

varying vec4 place;
varying vec4 ramp;
varying vec2 wave;

void main()
{
   gl_Position = MVPMatrix * VertexCoord;
   float one = VertexCoord.w; // always 1

   // The picture on the panel along the picture's own axes: a rotated game swaps them.
   vec2 shown = 0.5 * vec2(dot(abs(MVPMatrix[0].xy), OutputSize),
                           dot(abs(MVPMatrix[1].xy), OutputSize));
   // A picture larger than the panel gets the plain bilinear.
   vec2 scale = max(shown / InputSize, vec2(1.0));

   // the position, and two texels
   place.xy = TexCoord.xy;
   place.zw = one * 2.0 / TextureSize;

   // weight of the odd game pixel = 0.5 + (distance - 0.5) * scale = red * ramp.xy + ramp.zw.
   // An exact scale has the seams right at the edge of the panel pixels: 3/512 steeper there, so that
   // the weight reaches 0 and 1 in spite of the rounding of the wave.
   vec2 whole = step(abs(scale - floor(scale + 0.5)), vec2(1.0 / 256.0));
   vec2 slope = scale * (1.0 + whole * 3.0 / 512.0);
   ramp.xy = one * slope * (255.0 / 240.0);
   ramp.zw = one * (0.5 - slope * (0.5 + 8.0 / 240.0));

   // The wave starts in the middle of an even game pixel. Counted from the middle of the picture:
   // smaller numbers, one more bit of fraction.
   wave = 0.5 * (TexCoord.xy * TextureSize - 0.5) + 0.5 / 32.0 - floor(0.25 * InputSize);
}

#elif defined(FRAGMENT)

#ifdef GL_ES
#ifdef GL_FRAGMENT_PRECISION_HIGH
#define COORD highp
#else
#define COORD mediump
#endif
precision mediump float;
#else
#define COORD
#endif

uniform sampler2D Texture;
uniform sampler2D lume_wave;

varying COORD vec4 place;
varying COORD vec4 ramp;
varying COORD vec2 wave;

void main()
{
   COORD vec4 near = texture2D(lume_wave, wave);
   vec2 weight = clamp(near.rg * ramp.xy + ramp.zw, 0.0, 1.0);
   // one texel towards the odd game pixel
   COORD vec2 side = (near.ba - 0.5) * place.zw;
   // xy: the even game pixel, zw: the odd one
   COORD vec4 at = place.xyxy + (vec4(0.0, 0.0, 1.0, 1.0) - near.rgrg) * side.xyxy;
   vec3 top = mix(texture2D(Texture, at.xy).rgb, texture2D(Texture, at.zy).rgb, weight.x);
   vec3 low = mix(texture2D(Texture, at.xw).rgb, texture2D(Texture, at.zw).rgb, weight.x);
   gl_FragColor = vec4(mix(top, low, weight.y), 1.0);
}

#endif
