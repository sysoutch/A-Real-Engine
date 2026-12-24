// Shapes, groups of materials, holes, curves, and what stands on what.
import * as THREE from "three";

const scene = new THREE.Scene();
scene.background = new THREE.Color("#20242c");
scene.fog = new THREE.Fog("#20242c", 12, 26);
const camera = new THREE.PerspectiveCamera(45, innerWidth / innerHeight, 0.1, 100);
camera.position.set(0, 7, 15);
camera.lookAt(0, 0.5, 0);
const renderer = new THREE.WebGLRenderer({ antialias: true });
renderer.setSize(innerWidth, innerHeight);
document.body.append(renderer.domElement);
scene.add(new THREE.AmbientLight(0xffffff, 0.8));
const sun = new THREE.DirectionalLight(0xffffff, 3);
sun.position.set(-4, 8, 6);
scene.add(sun);

const star = new THREE.Shape();
for (let i = 0; i < 10; i++) {
  const [angle, r] = [(i / 10) * Math.PI * 2, i % 2 ? 0.4 : 1];
  star[i ? "lineTo" : "moveTo"](Math.sin(angle) * r, Math.cos(angle) * r);
}
star.holes.push(new THREE.Path().absarc(0, 0, 0.2, 0, Math.PI * 2, true));
const curve = new THREE.CatmullRomCurve3([[-1, 0, 0], [-0.4, 1, 0.4], [0.4, -0.6, -0.4], [1, 0.4, 0]].map((p) => new THREE.Vector3(...p)));
const shapes = [
  new THREE.BoxGeometry(1.4, 1.4, 1.4),
  new THREE.SphereGeometry(0.9, 32, 16, 0, Math.PI * 1.5),
  new THREE.CylinderGeometry(0.4, 0.8, 1.6, 24),
  new THREE.ConeGeometry(0.8, 1.6, 6),
  new THREE.CapsuleGeometry(0.5, 0.8, 8, 16),
  new THREE.TorusGeometry(0.7, 0.28, 16, 40),
  new THREE.TorusKnotGeometry(0.6, 0.2, 96, 12),
  new THREE.IcosahedronGeometry(0.9),
  new THREE.DodecahedronGeometry(0.9),
  new THREE.LatheGeometry([[0, -0.9], [0.6, -0.8], [0.25, 0], [0.7, 0.9]].map((p) => new THREE.Vector2(...p)), 24),
  new THREE.ExtrudeGeometry(star, { depth: 0.3, bevelSize: 0.06, bevelThickness: 0.06 }),
  new THREE.TubeGeometry(curve, 48, 0.16, 10),
  new THREE.RingGeometry(0.4, 0.9, 32),
  new THREE.CircleGeometry(0.9, 24, 0, 4.5),
  new THREE.ShapeGeometry(star),
];
const things = shapes.map((shape, i) => {
  const color = new THREE.Color().setHSL(i / shapes.length, 0.65, 0.55);
  const several = [0, 1, 2, 3, 4, 5].map((k) => new THREE.MeshLambertMaterial({ color: color.clone().offsetHSL(k * 0.08, 0, 0) }));
  const thing = new THREE.Mesh(shape, i === 0 ? several : new THREE.MeshStandardMaterial({ color, side: THREE.DoubleSide, roughness: 0.6 }));
  thing.position.set((i % 5) * 2.8 - 5.6, 0.9, Math.floor(i / 5) * 3.2 - 3.6);
  thing.rotation.set(0.3, 0.6, 0);
  scene.add(thing);
  return thing;
});
scene.add(new THREE.GridHelper(20, 20, 0xffffff, 0x556070));
const outline = new THREE.LineSegments(new THREE.EdgesGeometry(shapes[0]), new THREE.LineBasicMaterial({ color: 0xffffff }));
things[0].add(outline);
const wire = new THREE.Mesh(shapes[7], new THREE.MeshBasicMaterial({ color: 0xffffff, wireframe: true }));
wire.scale.setScalar(1.02);
things[7].add(wire);
renderer.setAnimationLoop(() => renderer.render(scene, camera));
