// Islands in the sky with grass, trees and flowers, all made from shapes.
import * as THREE from "three";
import { mergeGeometries } from "three/addons/utils/BufferGeometryUtils.js";

export const ISLANDS = [
	{ x: 0, y: 0, z: 0, size: 5 },
	{ x: 8.5, y: 0.8, z: -3.5, size: 3 },
	{ x: 13.5, y: 1.9, z: -10, size: 3.4 },
	{ x: 6, y: 2.8, z: -15, size: 3.2 },
	{ x: -3, y: 3.4, z: -13, size: 4 },
	{ x: -9, y: 1.6, z: -6, size: 3.2 },
];

// The same garden every time.
let seed = 7;
const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;

/** A shape with one color, so that many can be one mesh. */
function painted(shape, color) {
	const flat = shape.index ? shape.toNonIndexed() : shape;
	const { r, g, b } = new THREE.Color(color);
	const colors = new Float32Array(flat.attributes.position.count * 3);
	for (let i = 0; i < colors.length; i += 3) colors.set([r, g, b], i);
	return flat.setAttribute("color", new THREE.BufferAttribute(colors, 3));
}

/** Pushes the points of a shape around, the same ones the same way. */
function rough(shape, amount) {
	const { position } = shape.attributes;
	const p = new THREE.Vector3();
	for (let i = 0; i < position.count; i++) {
		p.fromBufferAttribute(position, i);
		const by = Math.sin(p.x * 5.1 + p.y * 3.3) * Math.cos(p.z * 4.7 - p.y * 2.1);
		position.setXYZ(i, p.x * (1 + by * amount), p.y, p.z * (1 + by * amount));
	}
	return shape;
}

export function makeIslands() {
	const stone = new THREE.MeshStandardMaterial({ vertexColors: true, flatShading: true, roughness: 0.9 });
	const ground = new THREE.Group();
	const plants = new THREE.Group();
	const flowers = [];
	for (const { x, y, z, size } of ISLANDS) {
		const parts = [
			painted(rough(new THREE.CylinderGeometry(size, size * 0.96, 0.5, 20), 0.03).translate(0, -0.25, 0), 0x6fae45),
			painted(rough(new THREE.CylinderGeometry(size * 0.94, size * 0.62, 1.4, 14, 2), 0.09).translate(0, -1.2, 0), 0x9a7550),
			painted(rough(new THREE.ConeGeometry(size * 0.6, size * 0.9, 11, 3), 0.14).rotateX(Math.PI).translate(0, -1.9 - size * 0.45, 0), 0x77726c),
		];
		const island = new THREE.Mesh(mergeGeometries(parts), stone);
		island.position.set(x, y, z);
		island.castShadow = island.receiveShadow = true;
		ground.add(island);

		for (let i = 0; i < Math.round(size); i++) {
			const [angle, far] = [random() * 7, size * (0.72 + random() * 0.14)];
			const tree = makeTree(0.75 + random() * 0.5, stone);
			tree.position.set(x + Math.cos(angle) * far, y, z + Math.sin(angle) * far);
			tree.rotation.y = random() * 7;
			ground.add(tree);
		}
		for (let i = 0; i < size * 14; i++) {
			const [angle, far] = [random() * 7, Math.sqrt(random()) * size * 0.92];
			flowers.push(new THREE.Vector3(x + Math.cos(angle) * far, y, z + Math.sin(angle) * far));
		}
	}
	plants.add(...makeFlowers(flowers));
	return { ground, plants, clouds: makeClouds() };
}

function makeTree(size, material) {
	const green = [0x4f8f3c, 0x5fa344, 0x78b84f];
	const parts = [painted(new THREE.CylinderGeometry(0.1, 0.17, 0.9, 7).translate(0, 0.45, 0), 0x7a5232)];
	green.forEach((color, i) => {
		const crown = new THREE.IcosahedronGeometry(0.75 - i * 0.16, 1);
		parts.push(painted(rough(crown, 0.12).scale(1, 0.8, 1).translate(i * 0.12 - 0.1, 1.25 + i * 0.5, i * 0.08), color));
	});
	const tree = new THREE.Mesh(mergeGeometries(parts), material);
	tree.scale.setScalar(size);
	tree.castShadow = tree.receiveShadow = true;
	return tree;
}

/** Hundreds of flowers and blades of grass that are drawn at once. */
function makeFlowers(places) {
	const petals = mergeGeometries([
		painted(new THREE.CylinderGeometry(0.012, 0.016, 0.26, 4).translate(0, 0.13, 0), 0x6a9a50),
		painted(new THREE.IcosahedronGeometry(0.07, 0).scale(1, 0.55, 1).translate(0, 0.28, 0), 0xffffff),
	]);
	const blade = painted(new THREE.ConeGeometry(0.035, 0.3, 3).translate(0, 0.15, 0), 0xffffff);
	const material = new THREE.MeshLambertMaterial({ vertexColors: true });
	const colors = [0xff7f9f, 0xffd257, 0xffffff, 0xb48cff];
	const at = new THREE.Object3D();
	const color = new THREE.Color();
	return [[petals, 1], [blade, 6]].map(([shape, count]) => {
		const many = new THREE.InstancedMesh(shape, material, places.length * count);
		for (let i = 0; i < many.count; i++) {
			const place = places[i % places.length];
			const isBlade = shape === blade;
			at.position.copy(place);
			if (isBlade) at.position.add({ x: random() * 0.5 - 0.25, y: 0, z: random() * 0.5 - 0.25 });
			at.rotation.set(random() * 0.4 - 0.2, random() * 7, random() * 0.4 - 0.2);
			at.scale.setScalar(0.7 + random() * 0.6);
			at.updateMatrix();
			many.setMatrixAt(i, at.matrix);
			many.setColorAt(i, isBlade ? color.setHSL(0.25 + random() * 0.05, 0.45, 0.4) : color.set(colors[i % 4]));
		}
		many.receiveShadow = true;
		return many;
	});
}

function makeClouds() {
	const clouds = new THREE.Group();
	const puff = new THREE.IcosahedronGeometry(1, 2);
	const white = new THREE.MeshLambertMaterial({ color: 0xffffff, transparent: true, opacity: 0.92 });
	for (let i = 0; i < 14; i++) {
		const cloud = new THREE.Group();
		for (let k = 0; k < 4; k++) {
			const part = new THREE.Mesh(puff, white);
			part.position.set(k * 1.5 - 2.2, random() * 0.7, random() * 1.4);
			part.scale.setScalar(1 + random() * 0.8);
			cloud.add(part);
		}
		const angle = (i / 14) * Math.PI * 2;
		cloud.position.set(Math.cos(angle) * (26 + random() * 16), random() * 16 - 9, Math.sin(angle) * (26 + random() * 16));
		cloud.rotation.y = -angle;
		clouds.add(cloud);
	}
	return clouds;
}
