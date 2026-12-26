// Lume Retro OS: "Sharp" in two passes, pass 2: the doubled picture to the panel (bilinear).
// SPDX-License-Identifier: GPL-2.0-or-later
//
// The doubled picture sits in the corner of a larger power-of-two buffer that RetroArch clears to
// black on every frame. Above 2x the last row and column of the panel reach past the picture, and
// the bilinear mixes some of that black in. Clamping the position would compute it with the 16-bit
// floats of the Mali-400, so the color is divided by the part of it that came from the picture.
//
// `position` has to be alone in its slot of varyings, or lima copies it through a 16-bit register
// (see lume-sharp.glsl): it is declared last, and `inside` fills a slot with four different values.

#if defined(VERTEX)

#ifdef GL_ES
precision highp float;
#endif

attribute vec4 VertexCoord;
attribute vec4 TexCoord;

uniform mat4 MVPMatrix;
uniform vec2 InputSize;
uniform vec2 TextureSize;

varying vec4 inside;
varying vec2 position;

void main()
{
   gl_Position = MVPMatrix * VertexCoord;
   // xy: 1 at the center of the last texel of the picture, 0 one texel further (one more when the
   // picture fills the buffer: no black there); z: the alpha (cut at 1 by the panel); w: the most
   // xy may count for
   vec2 left = InputSize + 0.5 - TexCoord.xy * TextureSize + step(TextureSize, InputSize);
   inside = vec4(left, 2.0 * VertexCoord.w, VertexCoord.w);
   position = TexCoord.xy;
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

varying COORD vec4 inside;
varying COORD vec2 position;

void main()
{
   vec2 part = min(inside.xy, inside.ww);
   gl_FragColor = vec4(texture2D(Texture, position).rgb / (part.x * part.y), inside.z);
}

#endif
