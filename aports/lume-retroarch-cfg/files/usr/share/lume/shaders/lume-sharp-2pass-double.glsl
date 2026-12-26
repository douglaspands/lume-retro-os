// Lume Retro OS: "Sharp" in two passes, pass 1: the picture as it is, doubled by the preset.
// SPDX-License-Identifier: GPL-2.0-or-later

#if defined(VERTEX)

#ifdef GL_ES
precision highp float;
#endif

attribute vec4 VertexCoord;
attribute vec4 TexCoord;

uniform mat4 MVPMatrix;

varying vec2 position;

void main()
{
   gl_Position = MVPMatrix * VertexCoord;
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

varying COORD vec2 position;

void main()
{
   gl_FragColor = vec4(texture2D(Texture, position).rgb, 1.0);
}

#endif
