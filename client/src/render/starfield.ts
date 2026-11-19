import * as THREE from "three";

/**
 * Background stars on a sphere. The view re-centres it on the camera every
 * frame so it reads as infinitely far away (no parallax).
 */
export function createStarfield(count = 6000, radius = 50_000): THREE.Points {
  const positions = new Float32Array(count * 3);
  const colors = new Float32Array(count * 3);
  const dir = new THREE.Vector3();
  const color = new THREE.Color();

  for (let i = 0; i < count; i++) {
    dir
      .randomDirection()
      .multiplyScalar(radius)
      .toArray(positions, i * 3);
    // Mostly dim white, a few brighter and slightly tinted.
    const brightness = 0.35 + Math.random() ** 6 * 0.65;
    color.setHSL(0.55 + (Math.random() - 0.5) * 0.25, 0.4, brightness).toArray(colors, i * 3);
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setAttribute("color", new THREE.BufferAttribute(colors, 3));

  const material = new THREE.PointsMaterial({
    size: 1.5,
    sizeAttenuation: false,
    vertexColors: true,
    depthWrite: false,
  });

  const stars = new THREE.Points(geometry, material);
  stars.frustumCulled = false;
  stars.renderOrder = -1;
  return stars;
}
