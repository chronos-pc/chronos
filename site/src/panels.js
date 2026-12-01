/*
 * Screenshots of the app floating in 3D, each one anchored to a placeholder of the page
 * (.shot-spot): same size and place when it crosses the middle of the screen, a little
 * depth and tilt the rest of the time, so the curve can pass in front of some and behind
 * others.
 */
import * as THREE from 'three';
import { clamp, roundedPlane, smooth } from './shapes.js';

const ASPECT = 1640 / 2480;
const RADIUS = 0.014;

export function createPanels(scene, { shadowMap }) {
  const imageGeometry = roundedPlane(1, ASPECT, RADIUS, 10);
  const frameGeometry = roundedPlane(1.012, ASPECT + 0.012, RADIUS + 0.006, 10);
  const shadowGeometry = new THREE.PlaneGeometry(1.45, ASPECT * 1.75);
  const items = [];

  function add(spot, texture, index) {
    const group = new THREE.Group();
    const shadow = new THREE.Mesh(
      shadowGeometry,
      new THREE.MeshBasicMaterial({ map: shadowMap, color: 0x000000, transparent: true, depthWrite: false }),
    );
    shadow.position.set(0, -0.05, -40);
    const frame = new THREE.Mesh(
      frameGeometry,
      new THREE.MeshBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.12, depthWrite: false }),
    );
    frame.position.z = -1;
    const image = new THREE.Mesh(
      imageGeometry,
      new THREE.MeshBasicMaterial({ map: texture, transparent: true, toneMapped: false }),
    );
    image.material.color.setScalar(0.9);
    group.add(shadow, frame, image);
    scene.add(group);
    items.push({
      spot,
      group,
      image,
      frame,
      shadow,
      z: Number(spot.dataset.z ?? 0),
      side: index % 2 ? -1 : 1,
      seed: index * 1.7,
      base: new THREE.Vector3(),
      rect: null,
    });
  }

  /** measure(el) → page rect; W: viewport width; D: camera distance. */
  function layout(measure, W, D) {
    for (const item of items) {
      item.rect = measure(item.spot);
      const k = (D - item.z) / D;
      const width = item.rect.width * k;
      item.group.scale.set(width, width, 1);
      item.base.set((item.rect.cx - W / 2) * k, -item.rect.cy, item.z);
    }
  }

  function update(now, scroll, H, pointer, still) {
    for (const item of items) {
      if (!item.rect) continue;
      // -1 above the middle of the screen, 0 in the middle, 1 below.
      const rel = (item.rect.cy - (scroll + H / 2)) / H;
      const shown = smooth(clamp(1.45 - Math.abs(rel)));
      const group = item.group;
      group.visible = shown > 0.002;
      if (!group.visible) continue;
      group.position.copy(item.base);
      const r = clamp(rel, -1.2, 1.2);
      if (!still) group.position.y += Math.sin(now * 0.0006 + item.seed) * 6;
      group.rotation.set(
        -r * 0.13 + pointer.y * 0.035,
        item.side * (0.17 * r + 0.06) + pointer.x * 0.05,
        item.side * r * 0.02,
      );
      item.image.material.opacity = shown;
      item.frame.material.opacity = 0.12 * shown;
      item.shadow.material.opacity = 0.75 * shown;
    }
  }

  return { add, layout, update };
}
