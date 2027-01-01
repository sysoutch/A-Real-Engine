// The pieces that shaders of pages are put together from. They have the names
// that pages know, and lines that pages look for to put something of their own
// there. What they do is asked from the engine, by names that begin with
// `engine`, see `glsl/names.rs`.

/** Values that pages may set themselves for each corner. Usually the engine
 * brings them, which leaves more room between corners and pixels. Each has its
 * kind, what it is otherwise, and some what the material needs to have for it. */
export const OWNABLE = {
  vUv: ["vec2", "uv"],
  vMapUv: ["vec2", "( mapTransform * vec3( uv, 1.0 ) ).xy"],
  vNormalMapUv: ["vec2", "( normalMapTransform * vec3( uv, 1.0 ) ).xy", "USE_NORMALMAP"],
  vEmissiveMapUv: ["vec2", "( emissiveMapTransform * vec3( uv, 1.0 ) ).xy", "USE_EMISSIVEMAP"],
  vRoughnessMapUv: ["vec2", "( roughnessMapTransform * vec3( uv, 1.0 ) ).xy", "USE_ROUGHNESSMAP"],
  vMetalnessMapUv: ["vec2", "( metalnessMapTransform * vec3( uv, 1.0 ) ).xy", "USE_METALNESSMAP"],
  vAoMapUv: ["vec2", "( aoMapTransform * vec3( uv, 1.0 ) ).xy", "USE_AOMAP"],
  vColor: ["vec3", "engineTint"],
  vNormal: ["vec3", "normalize( transformedNormal )"],
  vViewPosition: ["vec3", "- mvPosition.xyz"],
};
const owned = (names, line) => names.map((name) => {
  const needs = OWNABLE[name][2];
  return `#if defined( OWN_${name} )${needs ? ` && defined( ${needs} )` : ""}\n${line(name, ...OWNABLE[name])}\n#endif`;
}).join("\n");
const declared = (...names) => owned(names, (name, kind) => `varying ${kind} ${name};`);
const written = (...names) => owned(names, (name, kind, value) => `${name} = ${value};`);

/** The places on all images of a material. */
const PLACES = ["vUv", "vMapUv", "vNormalMapUv", "vEmissiveMapUv", "vRoughnessMapUv", "vMetalnessMapUv", "vAoMapUv"];

export const ShaderChunk = {
  common: `
#define PI 3.141592653589793
#define PI2 6.283185307179586
#define PI_HALF 1.5707963267948966
#define RECIPROCAL_PI 0.3183098861837907
#define RECIPROCAL_PI2 0.15915494309189535
#define EPSILON 1e-6
#define saturate( a ) clamp( a, 0.0, 1.0 )
#define whiteComplement( a ) ( 1.0 - saturate( a ) )
float pow2( const in float x ) { return x * x; }
vec3 pow2( const in vec3 x ) { return x * x; }
float pow3( const in float x ) { return x * x * x; }
float pow4( const in float x ) { float x2 = x * x; return x2 * x2; }
float max3( const in vec3 v ) { return max( max( v.x, v.y ), v.z ); }
float average( const in vec3 v ) { return dot( v, vec3( 0.3333333 ) ); }
float rand( const in vec2 uv ) { return fract( sin( mod( dot( uv, vec2( 12.9898, 78.233 ) ), PI ) ) * 43758.5453 ); }
struct IncidentLight { vec3 color; vec3 direction; bool visible; };
struct ReflectedLight { vec3 directDiffuse; vec3 directSpecular; vec3 indirectDiffuse; vec3 indirectSpecular; };
vec3 transformDirection( in vec3 dir, in mat4 matrix ) { return normalize( ( matrix * vec4( dir, 0.0 ) ).xyz ); }
vec3 inverseTransformDirection( in vec3 dir, in mat4 matrix ) { return normalize( ( vec4( dir, 0.0 ) * matrix ).xyz ); }
float luminance( const in vec3 rgb ) { return dot( rgb, vec3( 0.2126729, 0.7151522, 0.0721750 ) ); }
bool isPerspectiveMatrix( mat4 m ) { return m[ 2 ][ 3 ] == - 1.0; }
`,
  packing: `
vec3 packNormalToRGB( const in vec3 normal ) { return normalize( normal ) * 0.5 + 0.5; }
vec3 unpackRGBToNormal( const in vec3 rgb ) { return 2.0 * rgb.xyz - 1.0; }
float viewZToOrthographicDepth( const in float viewZ, const in float near, const in float far ) { return ( viewZ + near ) / ( near - far ); }
float orthographicDepthToViewZ( const in float depth, const in float near, const in float far ) { return depth * ( near - far ) - near; }
float viewZToPerspectiveDepth( const in float viewZ, const in float near, const in float far ) { return ( ( near + viewZ ) * far ) / ( ( far - near ) * viewZ ); }
float perspectiveDepthToViewZ( const in float depth, const in float near, const in float far ) { return ( near * far ) / ( ( far - near ) * depth - far ); }
`,

  // ------------------------------------------------------------- corners
  uv_pars_vertex: `
uniform mat3 mapTransform;
uniform mat3 normalMapTransform;
uniform mat3 emissiveMapTransform;
uniform mat3 roughnessMapTransform;
uniform mat3 metalnessMapTransform;
uniform mat3 aoMapTransform;
${declared(...PLACES)}`,
  uv_vertex: written(...PLACES),
  color_pars_vertex: declared("vColor"),
  color_vertex: `
vec3 engineTint = vec3( 1.0 );
#ifdef USE_COLOR
  engineTint *= color;
#endif
#ifdef USE_INSTANCING_COLOR
  engineTint *= instanceColor;
#endif
${written("vColor")}`,
  normal_pars_vertex: declared("vNormal"),
  beginnormal_vertex: `
vec3 objectNormal = vec3( normal );`,
  defaultnormal_vertex: `
#ifdef FLIP_SIDED
  objectNormal = - objectNormal;
#endif
vec3 transformedNormal = objectNormal;
#ifdef USE_INSTANCING
  transformedNormal = mat3( instanceMatrix ) * transformedNormal;
#endif
transformedNormal = normalMatrix * transformedNormal;`,
  normal_vertex: written("vNormal"),
  begin_vertex: `
vec3 transformed = vec3( position );`,
  project_vertex: `
vec4 mvPosition = vec4( transformed, 1.0 );
#ifdef USE_INSTANCING
  mvPosition = instanceMatrix * mvPosition;
#endif
mvPosition = modelViewMatrix * mvPosition;
gl_Position = projectionMatrix * mvPosition;`,
  worldpos_vertex: `
vec4 worldPosition = vec4( transformed, 1.0 );
#ifdef USE_INSTANCING
  worldPosition = instanceMatrix * worldPosition;
#endif
worldPosition = modelMatrix * worldPosition;`,

  // -------------------------------------------------------------- pixels
  uv_pars_fragment: declared(...PLACES),
  color_pars_fragment: declared("vColor"),
  normal_pars_fragment: declared("vNormal"),
  map_pars_fragment: `
#ifdef USE_MAP
  uniform sampler2D map;
#endif`,
  normalmap_pars_fragment: `
#ifdef USE_NORMALMAP
  uniform sampler2D normalMap;
  uniform vec2 normalScale;
#endif`,
  emissivemap_pars_fragment: `
#ifdef USE_EMISSIVEMAP
  uniform sampler2D emissiveMap;
#endif`,
  roughnessmap_pars_fragment: `
#ifdef USE_ROUGHNESSMAP
  uniform sampler2D roughnessMap;
#endif`,
  metalnessmap_pars_fragment: `
#ifdef USE_METALNESSMAP
  uniform sampler2D metalnessMap;
#endif`,
  aomap_pars_fragment: `
#ifdef USE_AOMAP
  uniform sampler2D aoMap;
#endif`,
  alphatest_pars_fragment: `
#ifdef USE_ALPHATEST
  uniform float alphaTest;
#endif`,
  clipping_planes_fragment: `
#if NUM_CLIPPING_PLANES > 0
  if ( engineIsCut() ) discard;
#endif`,
  map_fragment: `
#ifdef USE_MAP
  vec4 sampledDiffuseColor = texture2D( map, vMapUv );
  diffuseColor *= sampledDiffuseColor;
#endif`,
  color_fragment: `
#if defined( USE_COLOR ) || defined( USE_INSTANCING_COLOR )
  diffuseColor.rgb *= vColor;
#endif`,
  alphatest_fragment: `
#ifdef USE_ALPHATEST
  if ( diffuseColor.a < alphaTest ) discard;
#endif`,
  roughnessmap_fragment: `
float roughnessFactor = roughness;
#ifdef USE_ROUGHNESSMAP
  vec4 texelRoughness = engineSurface( vRoughnessMapUv );
  roughnessFactor *= texelRoughness.g;
#endif`,
  metalnessmap_fragment: `
float metalnessFactor = metalness;
#ifdef USE_METALNESSMAP
  vec4 texelMetalness = engineSurface( vMetalnessMapUv );
  metalnessFactor *= texelMetalness.b;
#endif`,
  normal_fragment_begin: `
float faceDirection = gl_FrontFacing ? 1.0 : - 1.0;
vec3 normal = normalize( vNormal );
#ifdef DOUBLE_SIDED
  normal *= faceDirection;
#endif
vec3 nonPerturbedNormal = normal;
#ifdef USE_NORMALMAP
  // How the image lies on the surface, before a page looks for another place on it.
  vec2 engineLaid = vNormalMapUv;
#endif`,
  normal_fragment_maps: `
#ifdef USE_NORMALMAP
  vec3 mapN = engineBump( vNormalMapUv );
  mapN.xy *= normalScale;
  normal = engineBend( normal, engineLaid, mapN );
#endif`,
  emissivemap_fragment: `
#ifdef USE_EMISSIVEMAP
  vec4 emissiveColor = engineGlow( vEmissiveMapUv );
  totalEmissiveRadiance *= emissiveColor.rgb;
#endif`,
  lights_fragment_begin: `
vec3 geometryPosition = - vViewPosition;
vec3 geometryNormal = normal;
vec3 geometryViewDir = isOrthographic ? vec3( 0.0, 0.0, 1.0 ) : normalize( vViewPosition );`,
  lights_fragment_end: `
reflectedLight.directDiffuse += engineLight( - geometryPosition, geometryNormal, diffuseColor, metalnessFactor, roughnessFactor, vec3( 0.0 ) );`,
  aomap_fragment: `
#ifdef USE_AOMAP
  reflectedLight.directDiffuse *= engineSurface( vAoMapUv ).r;
#endif`,
  opaque_fragment: `
#ifdef OPAQUE
  diffuseColor.a = 1.0;
#endif
gl_FragColor = vec4( outgoingLight, diffuseColor.a );`,
  tonemapping_fragment: `
#ifdef ENGINE_SURFACE
  gl_FragColor.rgb = engineFinish( gl_FragColor.rgb );
#elif defined( TONE_MAPPING )
  gl_FragColor.rgb = engineFilm( gl_FragColor.rgb );
#endif`,
  colorspace_fragment: `
gl_FragColor = vec4( engineScreen( gl_FragColor.rgb ), gl_FragColor.a );`,

  // ----------------------------------- fog, only for whole shaders of pages
  fog_pars_vertex: `
#ifdef USE_FOG
  varying float vFogDepth;
#endif`,
  fog_vertex: `
#ifdef USE_FOG
  vFogDepth = - mvPosition.z;
#endif`,
  fog_pars_fragment: `
#ifdef USE_FOG
  uniform vec3 fogColor;
  varying float vFogDepth;
  #ifdef FOG_EXP2
    uniform float fogDensity;
  #else
    uniform float fogNear;
    uniform float fogFar;
  #endif
#endif`,
  fog_fragment: `
#ifdef USE_FOG
  #ifdef FOG_EXP2
    float fogFactor = 1.0 - exp( - fogDensity * fogDensity * vFogDepth * vFogDepth );
  #else
    float fogFactor = smoothstep( fogNear, fogFar, vFogDepth );
  #endif
  gl_FragColor.rgb = mix( gl_FragColor.rgb, fogColor, fogFactor );
#endif`,
  premultiplied_alpha_fragment: `
#ifdef PREMULTIPLIED_ALPHA
  gl_FragColor.rgb *= gl_FragColor.a;
#endif`,
};
// What the engine does by itself, or never.
for (const name of [
  "alphahash_fragment", "alphahash_pars_fragment", "alphamap_fragment", "alphamap_pars_fragment",
  "batching_pars_vertex", "batching_vertex", "bsdfs", "bumpmap_pars_fragment", "clearcoat_normal_fragment_begin",
  "clearcoat_normal_fragment_maps", "clearcoat_pars_fragment", "clipping_planes_pars_fragment", "clipping_planes_pars_vertex",
  "clipping_planes_vertex", "colorspace_pars_fragment", "cube_uv_reflection_fragment", "displacementmap_pars_vertex",
  "displacementmap_vertex", "dithering_fragment", "dithering_pars_fragment", "envmap_fragment",
  "envmap_common_pars_fragment", "envmap_pars_fragment", "envmap_pars_vertex", "envmap_physical_pars_fragment", "envmap_vertex",
  "gradientmap_pars_fragment", "iridescence_fragment", "iridescence_pars_fragment", "lightmap_pars_fragment",
  "lights_fragment_maps", "lights_lambert_fragment", "lights_lambert_pars_fragment", "lights_pars_begin",
  "lights_phong_fragment", "lights_phong_pars_fragment", "lights_physical_fragment", "lights_physical_pars_fragment",
  "logdepthbuf_fragment", "logdepthbuf_pars_fragment", "logdepthbuf_pars_vertex", "logdepthbuf_vertex",
  "morphcolor_vertex", "morphinstance_vertex", "morphnormal_vertex", "morphtarget_pars_vertex",
  "morphtarget_vertex", "shadowmap_pars_fragment",
  "shadowmap_pars_vertex", "shadowmap_vertex", "shadowmask_pars_fragment", "skinbase_vertex", "skinning_pars_vertex",
  "skinning_vertex", "skinnormal_vertex", "specularmap_fragment", "specularmap_pars_fragment", "tonemapping_pars_fragment",
  "transmission_fragment", "transmission_pars_fragment",
]) ShaderChunk[name] = "";

const include = (names) => names.trim().split(/\s+/).map((name) => `#include <${name}>`).join("\n");

const vertex = `
${declared("vViewPosition")}
${include(`common batching_pars_vertex uv_pars_vertex displacementmap_pars_vertex color_pars_vertex fog_pars_vertex
  normal_pars_vertex morphtarget_pars_vertex skinning_pars_vertex shadowmap_pars_vertex logdepthbuf_pars_vertex
  clipping_planes_pars_vertex`)}
void main() {
  ${include(`uv_vertex color_vertex morphinstance_vertex morphcolor_vertex batching_vertex beginnormal_vertex
    morphnormal_vertex skinbase_vertex skinnormal_vertex defaultnormal_vertex normal_vertex begin_vertex morphtarget_vertex
    skinning_vertex displacementmap_vertex project_vertex logdepthbuf_vertex clipping_planes_vertex`)}
  ${written("vViewPosition")}
  ${include("worldpos_vertex shadowmap_vertex fog_vertex")}
  normal = objectNormal;
  enginePlace( transformed );
}
`;

const ending = include(`opaque_fragment tonemapping_fragment colorspace_fragment fog_fragment premultiplied_alpha_fragment
  dithering_fragment`);

const lit = `
uniform vec3 diffuse;
uniform vec3 emissive;
uniform float roughness;
uniform float metalness;
uniform float opacity;
${declared("vViewPosition")}
${include(`common packing dithering_pars_fragment color_pars_fragment uv_pars_fragment map_pars_fragment alphamap_pars_fragment
  alphatest_pars_fragment alphahash_pars_fragment aomap_pars_fragment lightmap_pars_fragment emissivemap_pars_fragment
  iridescence_pars_fragment cube_uv_reflection_fragment envmap_common_pars_fragment envmap_physical_pars_fragment
  fog_pars_fragment lights_pars_begin normal_pars_fragment lights_physical_pars_fragment transmission_pars_fragment
  shadowmap_pars_fragment bumpmap_pars_fragment normalmap_pars_fragment clearcoat_pars_fragment roughnessmap_pars_fragment
  metalnessmap_pars_fragment logdepthbuf_pars_fragment clipping_planes_pars_fragment`)}
void main() {
  vec4 diffuseColor = vec4( diffuse, opacity );
  #include <clipping_planes_fragment>
  ReflectedLight reflectedLight = ReflectedLight( vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ) );
  vec3 totalEmissiveRadiance = emissive;
  ${include(`logdepthbuf_fragment map_fragment color_fragment alphamap_fragment alphatest_fragment alphahash_fragment
    roughnessmap_fragment metalnessmap_fragment normal_fragment_begin normal_fragment_maps clearcoat_normal_fragment_begin
    clearcoat_normal_fragment_maps emissivemap_fragment lights_physical_fragment lights_fragment_begin lights_fragment_maps
    lights_fragment_end aomap_fragment`)}
  vec3 totalDiffuse = reflectedLight.directDiffuse + reflectedLight.indirectDiffuse;
  vec3 totalSpecular = reflectedLight.directSpecular + reflectedLight.indirectSpecular;
  #include <transmission_fragment>
  vec3 outgoingLight = totalDiffuse + totalSpecular + totalEmissiveRadiance;
  ${ending}
}
`;

const plain = `
uniform vec3 diffuse;
uniform float opacity;
${include(`common dithering_pars_fragment color_pars_fragment uv_pars_fragment map_pars_fragment alphamap_pars_fragment
  alphatest_pars_fragment alphahash_pars_fragment aomap_pars_fragment lightmap_pars_fragment envmap_common_pars_fragment
  envmap_pars_fragment fog_pars_fragment specularmap_pars_fragment logdepthbuf_pars_fragment clipping_planes_pars_fragment`)}
void main() {
  vec4 diffuseColor = vec4( diffuse, opacity );
  #include <clipping_planes_fragment>
  ${include(`logdepthbuf_fragment map_fragment color_fragment alphamap_fragment alphatest_fragment alphahash_fragment
    specularmap_fragment`)}
  ReflectedLight reflectedLight = ReflectedLight( vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ), vec3( 0.0 ) );
  reflectedLight.indirectDiffuse += vec3( 1.0 );
  reflectedLight.indirectDiffuse *= diffuseColor.rgb;
  vec3 outgoingLight = reflectedLight.indirectDiffuse;
  #include <envmap_fragment>
  ${ending}
}
`;

/** The shaders that pages change with `onBeforeCompile`. */
export const LIT = { vertexShader: vertex, fragmentShader: lit };
export const PLAIN = { vertexShader: vertex, fragmentShader: plain };
