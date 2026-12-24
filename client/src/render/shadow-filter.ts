/**
 * GLSL: `softShadow(map, at)`, how much light reaches `at` (shadow map
 * coordinates and depth), averaged over 5 × 5 texels of `map`.
 *
 * Seen from a seat, a shadow map's texels are big, and a fixed pattern of taps
 * shows them as steps along a shadow's edge. These nine taps are placed and
 * weighted so the hardware's bilinear comparison sums a tent over the texels,
 * and the edge stays straight (Ignacio Castaño's shadow filter for The
 * Witness). Five taps first look for an edge: away from one, they're enough.
 */
export const softShadowPars = /* glsl */ `
  #ifndef SOFT_SHADOW
  #define SOFT_SHADOW
  float softShadow( highp sampler2DShadow map, vec3 at ) {
    vec2 size = vec2( textureSize( map, 0 ) );
    vec2 reach = 2.0 / size;
    float first =
      texture( map, at ) +
      texture( map, vec3( at.xy - reach, at.z ) ) +
      texture( map, vec3( at.xy + reach, at.z ) ) +
      texture( map, vec3( at.x - reach.x, at.y + reach.y, at.z ) ) +
      texture( map, vec3( at.x + reach.x, at.y - reach.y, at.z ) );
    if ( first == 0.0 || first == 5.0 ) return first * 0.2;

    vec2 uv = at.xy * size + 0.5;
    vec2 base = floor( uv );
    vec2 s = uv - base;
    base = ( base - 0.5 ) / size;
    vec2 w0 = 4.0 - 3.0 * s, w2 = 1.0 + 3.0 * s;
    vec2 t0 = ( ( 3.0 - 2.0 * s ) / w0 - 2.0 ) / size + base;
    vec2 t1 = ( 3.0 + s ) / 7.0 / size + base;
    vec2 t2 = ( s / w2 + 2.0 ) / size + base;
    float sum =
      w0.y * ( w0.x * texture( map, vec3( t0.x, t0.y, at.z ) ) + 7.0 * texture( map, vec3( t1.x, t0.y, at.z ) ) + w2.x * texture( map, vec3( t2.x, t0.y, at.z ) ) ) +
      7.0 * ( w0.x * texture( map, vec3( t0.x, t1.y, at.z ) ) + 7.0 * texture( map, vec3( t1.x, t1.y, at.z ) ) + w2.x * texture( map, vec3( t2.x, t1.y, at.z ) ) ) +
      w2.y * ( w0.x * texture( map, vec3( t0.x, t2.y, at.z ) ) + 7.0 * texture( map, vec3( t1.x, t2.y, at.z ) ) + w2.x * texture( map, vec3( t2.x, t2.y, at.z ) ) );
    return sum / 144.0;
  }
  #endif
`;
