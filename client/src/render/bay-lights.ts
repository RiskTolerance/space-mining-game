import * as THREE from "three";

import type { EntityFrame } from "../game/snapshots";
import type { Model } from "./models";
import { softShadowPars } from "./shadow-filter";

/**
 * Each lamp stands at the Meridian model's `BayLight…` empty of the same
 * number, looking along the empty's -Z. `candela` is on three's scale, where
 * the sun is 3.5 lux. `edge` and `full` are degrees off the beam's axis: where
 * the light ends, and where it's at full strength.
 */
const LAMPS = [
  { candela: 600, edge: 66, full: 34 }, // over the bow of the tug in berth 1
  { candela: 600, edge: 66, full: 34 }, // over the bow of the tug in berth 2
  { candela: 320, edge: 66, full: 30 }, // over the crew aisle, at the airlock
  { candela: 800, edge: 56, full: 18 }, // under the hoods' lip, at the approach guides
] as const;
const LAMP_COLOR = 0xffdcb4;
/** Where a lamp's light has faded to nothing, m. */
const LAMP_RANGE = 62;
/**
 * Light bounced round the bay, in lux, where it's strongest: just over the
 * deck between the berths. Surfaces facing the lit deck get `FROM_DECK`, those
 * facing the ceiling and its cold strips get `FROM_CEILING`. `POOL` is how far
 * out the bounce has halved (deck frame, m), which leaves the bay's corners dark.
 */
const FROM_DECK = new THREE.Color(0xffd8b0).multiplyScalar(0.7);
const FROM_CEILING = new THREE.Color(0xd8e6e8).multiplyScalar(0.8);
const POOL = { at: new THREE.Vector3(9, 0, -5), halved: new THREE.Vector3(13, 17, 12) };
/** How much of the bounce gets into the cab. */
const CAB_FILL = 0.7;

/** Texels a side in each lamp's shadow map. The four maps share one texture, two by two. */
const TILE = 2048;
/** How far along its normal a surface is moved before the shadow test, m. */
const NORMAL_BIAS = 0.05;

/**
 * Takes the Meridian's frame to the flight deck's (`OPS` in
 * assets/meridian/build.py): x out of the bay's mouth, y across the berths
 * towards the ship's nose, z up from the deck.
 */
const DECK_FROM_SHIP = new THREE.Matrix4().set(0, -1, 0, -32, 0, 0, -1, 55, 1, 0, 0, 0, 0, 0, 0, 1);
/** The bay's inner faces in the deck's frame, m. The sun never gets past `sunless`. */
const BAY = { rear: -7.1, sunless: 20, mouth: 24, cheek: 23.05, deck: -6, ceiling: 10.3 };
/** Everything the lamps can light is within `REACH` m of `CENTRE` (deck frame). */
const CENTRE = new THREE.Vector3(24, 0, 0);
const REACH = 66;
/** What of the Meridian casts the lamps' shadows: its triangles in this box (deck frame). */
const CASTERS = new THREE.Box3(new THREE.Vector3(-15, -30, -13), new THREE.Vector3(45, 30, 16));

/** A tug that has moved (m) and turned (radians) less than this since the shadows were drawn hasn't moved. */
const STILL = 0.004;
const UNTURNED = 0.001;

const glsl = (n: number) => n.toFixed(4);
const vec3 = (v: THREE.Vector3 | THREE.Color) => `vec3( ${v.toArray().map(glsl).join(", ")} )`;

const pars = /* glsl */ `
  ${softShadowPars}
  uniform mat4 uDeckFromView;
  uniform vec3 uLampAt[ ${LAMPS.length} ]; // view space, as is the aim
  uniform vec3 uLampAim[ ${LAMPS.length} ];
  uniform vec3 uLampBeam[ ${LAMPS.length} ]; // cosines where the beam ends and is full; candela
  uniform mat4 uLampMap[ ${LAMPS.length} ]; // view space to the shadow texture
  uniform vec3 uLampColor;
  uniform highp sampler2DShadow uLampShadow;

  // 1 between the bay's walls, out of the mouth too, and 0 outside them.
  float betweenWalls( vec3 at ) {
    vec3 inside = vec3(
      at.x - ${glsl(BAY.rear)},
      ${glsl(BAY.cheek)} - abs( at.y ),
      min( at.z - ${glsl(BAY.deck)}, ${glsl(BAY.ceiling)} - at.z ) );
    vec3 edge = smoothstep( vec3( -0.6 ), vec3( 0.4 ), inside );
    return edge.x * edge.y * edge.z;
  }

  // The light bounced round the bay onto a point facing along n (deck frame).
  vec3 bayFill( vec3 at, vec3 n ) {
    vec3 away = ( at - ${vec3(POOL.at)} ) / ${vec3(POOL.halved)};
    return mix( ${vec3(FROM_DECK)}, ${vec3(FROM_CEILING)}, 0.5 + 0.5 * n.z ) / ( 1.0 + dot( away, away ) );
  }
`;

/**
 * three's lights, but with the sun's shadow map left alone in the bay, which
 * the sun never reaches. The lookups saved pay for some of the lamps.
 */
const SUNLESS_BAY_LIGHTS = THREE.ShaderChunk.lights_fragment_begin.replace(
  "? getSunShadow(",
  "? sunless ? 0.0 : getSunShadow(",
);

/** Goes before three's own lights. */
const place = /* glsl */ `
  vec3 deckAt = ( uDeckFromView * vec4( - vViewPosition, 1.0 ) ).xyz;
  vec3 fromBay = deckAt - ${vec3(CENTRE)};
  bool nearBay = dot( fromBay, fromBay ) < ${glsl(REACH ** 2)};
  vec3 deckNormal = mat3( uDeckFromView ) * normal;
  // Tested 1 m off the surface, so the walls' outer faces are out in the open.
  float walled = nearBay ? betweenWalls( deckAt + deckNormal ) : 0.0;
  // How much of the sky the bay hides, easing over the mouth.
  float cover = walled * ( 1.0 - smoothstep( ${glsl(BAY.mouth - 8)}, ${glsl(BAY.mouth + 14)}, deckAt.x ) );
  bool sunless = walled == 1.0 && deckAt.x < ${glsl(BAY.sunless)};
`;

/** Goes after three's own lights and reflections, before three sums the indirect light. */
const lights = /* glsl */ `
  if ( nearBay ) {
    vec3 fill = BAY_FILL * bayFill( deckAt, deckNormal );
    irradiance = mix( irradiance, fill, cover );
    iblIrradiance *= 1.0 - cover;
    radiance = mix( radiance, fill * RECIPROCAL_PI, cover );

    #ifdef BAY_LAMPS
    #pragma unroll_loop_start
    for ( int i = 0; i < ${LAMPS.length}; i ++ ) {
      {
        vec3 toLamp = uLampAt[ i ] - geometryPosition;
        float d2 = dot( toLamp, toLamp );
        vec3 l = toLamp * inversesqrt( d2 );
        float beam = smoothstep( uLampBeam[ i ].x, uLampBeam[ i ].y, - dot( l, uLampAim[ i ] ) );
        float faded = saturate( 1.0 - pow2( d2 / ${glsl(LAMP_RANGE ** 2)} ) );
        if ( beam * faded > 0.0 && dot( l, geometryNormal ) > 0.0 ) {
          vec4 onMap = uLampMap[ i ] * vec4( geometryPosition + geometryNormal * ${glsl(NORMAL_BIAS)}, 1.0 );
          float lit = softShadow( uLampShadow, onMap.xyz / onMap.w );
          directLight.direction = l;
          directLight.color = uLampColor * ( uLampBeam[ i ].z * beam * faded * faded * lit / max( d2, 1.0 ) );
          RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );
        }
      }
    }
    #pragma unroll_loop_end
    #endif
  }
`;

const _view = new THREE.Matrix4();
const _shipFromView = new THREE.Matrix4();
const _at = new THREE.Vector3();
const _deck = new THREE.Vector3();
const _turn = new THREE.Quaternion();
const _tugTurn = new THREE.Quaternion();
const _one = new THREE.Vector3(1, 1, 1);

/**
 * The floodlights in the Meridian's bay, and the shade the bay stands in.
 *
 * three.js lights cost every lit material in the scene, asteroids included,
 * so these lamps aren't in the scene. They're a term added only to the
 * materials that can be in the bay (`light`): the Meridian's and the tugs', in
 * the world and in the cab. A fragment out of the lamps' reach costs one
 * distance test.
 *
 * The lamps cast shadows from the bay's part of the Meridian and from the
 * tugs. Lamps and bay stand still together, so the shadows are only redrawn
 * while a tug moves near the bay.
 *
 * The world's camera and the cab's share one view space (Cockpit's
 * `placeWorldCamera`), so one set of uniforms serves both passes.
 */
export class BayLights {
  private readonly uniforms: Record<string, THREE.IUniform>;
  /** Each lamp's shadow camera, standing at the lamp in the Meridian's frame. */
  private readonly cameras = LAMPS.map(
    (lamp) => new THREE.PerspectiveCamera(2 * lamp.edge + 2, 1, 0.8, LAMP_RANGE),
  );
  /** Takes the Meridian's frame to each lamp's part of the shadow texture. */
  private readonly maps = LAMPS.map(() => new THREE.Matrix4());
  private readonly shadow: THREE.WebGLRenderTarget;

  /** What casts the lamps' shadows, in the Meridian's frame. */
  private readonly casters = new THREE.Scene();
  private readonly casterMaterial = new THREE.MeshBasicMaterial({
    colorWrite: false,
    side: THREE.BackSide,
  });
  private readonly tugs: THREE.Mesh[] = [];
  private tugGeometry: THREE.BufferGeometry | null = null;
  /** The shadows are out of date: a tug moved in the bay, or a model loaded. */
  private stale = true;

  constructor() {
    const depth = new THREE.DepthTexture(2 * TILE, 2 * TILE, THREE.UnsignedShortType);
    depth.compareFunction = THREE.LessEqualCompare;
    depth.minFilter = depth.magFilter = THREE.LinearFilter;
    this.shadow = new THREE.WebGLRenderTarget(2 * TILE, 2 * TILE, {
      depthTexture: depth,
      format: THREE.RedFormat, // nothing draws colour: the least memory three allows
    });
    const cos = (degrees: number) => Math.cos(THREE.MathUtils.degToRad(degrees));
    this.uniforms = {
      // Far from the bay until `sync` first places it.
      uDeckFromView: { value: new THREE.Matrix4().makeTranslation(1e6, 0, 0) },
      uLampAt: { value: LAMPS.map(() => new THREE.Vector3()) },
      uLampAim: { value: LAMPS.map(() => new THREE.Vector3(0, 0, -1)) },
      uLampBeam: {
        value: LAMPS.map((l) => new THREE.Vector3(cos(l.edge), cos(l.full), l.candela)),
      },
      uLampMap: { value: LAMPS.map(() => new THREE.Matrix4()) },
      uLampColor: { value: new THREE.Color(LAMP_COLOR) },
      uLampShadow: { value: depth },
    };
  }

  /** Has every lit material under `root` take the lamps' light and the bay's shade. */
  light(root: THREE.Object3D): void {
    const seen = new Set<THREE.Material>();
    root.traverse((obj) => {
      if (!(obj instanceof THREE.Mesh)) return;
      const material = obj.material as THREE.Material;
      if (seen.has(material)) return;
      seen.add(material);
      if (material instanceof THREE.MeshStandardMaterial) this.lightMaterial(material);
    });
  }

  /**
   * Has `material` take the lamps' light and the bay's shade, on top of its
   * other changes to three's shader. The cab's materials get less of the light
   * bounced round the bay, and its glass takes none from the lamps: it covers
   * most of the screen from a seat, and shows them only as faint smudges.
   */
  lightMaterial(material: THREE.MeshStandardMaterial, cab = false): void {
    const lamps = !(cab && material.transparent);
    const before = material.onBeforeCompile.bind(material);
    const key = material.customProgramCacheKey();
    material.onBeforeCompile = (shader, renderer) => {
      before(shader, renderer);
      Object.assign(shader.uniforms, this.uniforms);
      const defines = [
        `#define BAY_FILL ${glsl(cab ? CAB_FILL : 1)}`,
        ...(lamps ? ["#define BAY_LAMPS"] : []),
      ].join("\n");
      shader.fragmentShader = shader.fragmentShader
        .replace(
          "#include <lights_pars_begin>",
          `#include <lights_pars_begin>\n${defines}\n${pars}`,
        )
        .replace(
          "#include <lights_physical_fragment>",
          `#include <lights_physical_fragment>\n${place}`,
        )
        .replace("#include <lights_fragment_begin>", SUNLESS_BAY_LIGHTS)
        .replace(
          "#include <lights_fragment_maps>",
          `if ( cover < 1.0 ) {\n#include <lights_fragment_maps>\n}\n${lights}`,
        );
    };
    material.customProgramCacheKey = () => `${key}+bay${cab ? "-cab" : ""}${lamps ? "" : "-unlit"}`;
  }

  /** Stands the lamps at the Meridian's anchors, and has its bay cast their shadows. */
  setMeridianModel(model: Model): void {
    this.cameras.forEach((camera, i) => {
      const anchor = model.scene.getObjectByName(`BayLight0${i + 1}`);
      if (!anchor) {
        console.error(`bay lights: the Meridian has no BayLight0${i + 1}`);
        return;
      }
      anchor.getWorldPosition(camera.position);
      anchor.getWorldQuaternion(camera.quaternion);
      camera.updateMatrixWorld();
      const [column, row] = [i % 2, Math.floor(i / 2)];
      this.maps[i]!.makeTranslation((column + 0.5) / 2, (row + 0.5) / 2, 0.5)
        .scale(_at.set(0.25, 0.25, 0.5))
        .multiply(camera.projectionMatrix)
        .multiply(camera.matrixWorldInverse);
    });
    const bay = casterGeometry(
      model.scene,
      () => true,
      (at) => CASTERS.containsPoint(at.applyMatrix4(DECK_FROM_SHIP)),
    );
    this.casters.add(new THREE.Mesh(bay, this.casterMaterial));
    this.stale = true;
  }

  /** Has tugs shaped like `model` cast shadows: all of it but its glass, screens and switches. */
  setTugModel(model: Model): void {
    this.tugGeometry = casterGeometry(
      model.scene,
      (mesh) => !/^(Control|Screen|Numeral)/.test(mesh.name),
      () => true,
    );
    for (const mesh of this.tugs) mesh.geometry = this.tugGeometry;
    this.stale = true;
  }

  /**
   * Places the lamps for this frame's `camera`, which is in scene coordinates
   * with the world position `origin` at the scene's origin, and notes which
   * tugs have moved in the bay.
   */
  sync(
    meridian: EntityFrame | undefined,
    tugs: readonly EntityFrame[],
    camera: THREE.Camera,
    origin: THREE.Vector3,
  ): void {
    if (!meridian) return;
    _view
      .compose(_at.subVectors(meridian.position, origin), meridian.orientation, _one)
      .premultiply(camera.matrixWorldInverse); // the Meridian's frame to view space
    _shipFromView.copy(_view).invert();
    const at = this.uniforms.uLampAt!.value as THREE.Vector3[];
    const aim = this.uniforms.uLampAim!.value as THREE.Vector3[];
    const map = this.uniforms.uLampMap!.value as THREE.Matrix4[];
    this.cameras.forEach((lamp, i) => {
      at[i]!.copy(lamp.position).applyMatrix4(_view);
      lamp.getWorldDirection(aim[i]!).transformDirection(_view);
      map[i]!.multiplyMatrices(this.maps[i]!, _shipFromView);
    });
    const deck = this.uniforms.uDeckFromView!.value as THREE.Matrix4;
    deck.multiplyMatrices(DECK_FROM_SHIP, _shipFromView);

    this.placeTugs(meridian, tugs);
  }

  /** Redraws the lamps' shadows if a tug has moved in the bay since they were last drawn. */
  drawShadows(renderer: THREE.WebGLRenderer): void {
    if (!this.stale) return;
    this.stale = false;
    const target = renderer.getRenderTarget();
    const autoClear = renderer.autoClear;
    renderer.autoClear = false;
    this.shadow.viewport.set(0, 0, 2 * TILE, 2 * TILE);
    renderer.setRenderTarget(this.shadow);
    renderer.clear();
    this.cameras.forEach((camera, i) => {
      this.shadow.viewport.set((i % 2) * TILE, Math.floor(i / 2) * TILE, TILE, TILE);
      renderer.setRenderTarget(this.shadow);
      renderer.render(this.casters, camera);
    });
    renderer.autoClear = autoClear;
    renderer.setRenderTarget(target);
  }

  /** Moves the tugs that cast shadows. One out of the lamps' reach casts none. */
  private placeTugs(meridian: EntityFrame, tugs: readonly EntityFrame[]): void {
    if (!this.tugGeometry) return;
    while (this.tugs.length < tugs.length) {
      const mesh = new THREE.Mesh(this.tugGeometry, this.casterMaterial);
      mesh.visible = false;
      this.tugs.push(mesh);
      this.casters.add(mesh);
    }
    _turn.copy(meridian.orientation).invert();
    this.tugs.forEach((mesh, i) => {
      const tug = tugs[i];
      let near = false;
      if (tug) {
        _at.subVectors(tug.position, meridian.position).applyQuaternion(_turn);
        near = _deck.copy(_at).applyMatrix4(DECK_FROM_SHIP).distanceTo(CENTRE) < REACH;
      }
      if (near !== mesh.visible) this.stale = true;
      mesh.visible = near;
      if (!tug || !near) return;
      _tugTurn.multiplyQuaternions(_turn, tug.orientation);
      if (mesh.position.distanceTo(_at) < STILL && mesh.quaternion.angleTo(_tugTurn) < UNTURNED) {
        return;
      }
      mesh.position.copy(_at);
      mesh.quaternion.copy(_tugTurn);
      this.stale = true;
    });
  }
}

/**
 * The positions of `root`'s opaque meshes that `wanted` picks, as one
 * geometry, keeping the triangles with a corner that `inside` accepts.
 */
function casterGeometry(
  root: THREE.Object3D,
  wanted: (mesh: THREE.Mesh) => boolean,
  inside: (at: THREE.Vector3) => boolean,
): THREE.BufferGeometry {
  const positions: number[] = [];
  const indices: number[] = [];
  const corner = new THREE.Vector3();
  root.updateMatrixWorld(true);
  root.traverse((obj) => {
    if (!(obj instanceof THREE.Mesh) || !wanted(obj)) return;
    if ((obj.material as THREE.Material).transparent) return;
    const at = obj.geometry.attributes.position as THREE.BufferAttribute;
    const index = obj.geometry.index as THREE.BufferAttribute;
    const place = (i: number) => corner.fromBufferAttribute(at, i).applyMatrix4(obj.matrixWorld);
    const kept = Array.from({ length: at.count }, (_, i) => inside(place(i)));
    const moved = new Map<number, number>();
    for (let t = 0; t < index.count; t += 3) {
      const corners = [index.getX(t), index.getX(t + 1), index.getX(t + 2)];
      if (!corners.some((c) => kept[c])) continue;
      for (const c of corners) {
        let to = moved.get(c);
        if (to === undefined) {
          to = positions.length / 3;
          moved.set(c, to);
          positions.push(...place(c).toArray());
        }
        indices.push(to);
      }
    }
  });
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.setIndex(indices);
  return geometry;
}
