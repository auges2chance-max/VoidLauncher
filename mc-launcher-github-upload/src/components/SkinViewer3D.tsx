import { useEffect, useRef, useState } from "react";
import { Pause, Play, RotateCcw, RefreshCw } from "lucide-react";
import { IdleAnimation, SkinViewer, WalkingAnimation } from "skinview3d";
import * as THREE from "three";
import type { CosmeticsProfile } from "../types";

interface SkinViewer3DProps {
  skinDataUrl: string | null;
  slim: boolean;
  cosmetics: CosmeticsProfile;
  width?: number;
  height?: number;
}

/** Generates a clean offline 64x64 Steve skin data URL when no network skin is loaded yet */
function buildFallbackSteveSkin(): string {
  const c = document.createElement("canvas");
  c.width = 64;
  c.height = 64;
  const ctx = c.getContext("2d")!;

  const fill = (x: number, y: number, w: number, h: number, color: string) => {
    ctx.fillStyle = color;
    ctx.fillRect(x, y, w, h);
  };

  // Head (8,8,8,8 front + sides + top)
  fill(0, 0, 32, 16, "#4d3522"); // Hair base
  fill(8, 8, 8, 8, "#d2a27d"); // Face
  fill(8, 8, 8, 2, "#4d3522"); // Hairline
  fill(8, 10, 1, 1, "#4d3522");
  fill(15, 10, 1, 1, "#4d3522");
  // Eyes
  fill(9, 12, 1, 1, "#ffffff");
  fill(10, 12, 1, 1, "#4b38b5");
  fill(13, 12, 1, 1, "#4b38b5");
  fill(14, 12, 1, 1, "#ffffff");
  // Nose & mouth
  fill(11, 13, 2, 1, "#b47f5d");
  fill(10, 14, 4, 2, "#7c4c34");
  fill(11, 14, 2, 1, "#c08867");

  // Torso (cyan shirt)
  fill(16, 16, 24, 16, "#1499a8");
  fill(20, 20, 8, 12, "#17abbc");
  fill(22, 20, 4, 2, "#d2a27d");

  // Arms (cyan sleeves + skin)
  fill(40, 16, 16, 16, "#d2a27d");
  fill(40, 16, 16, 6, "#1499a8");
  fill(32, 48, 16, 16, "#d2a27d");
  fill(32, 48, 16, 6, "#1499a8");

  // Legs (indigo jeans + shoes)
  fill(0, 16, 16, 16, "#373a9b");
  fill(0, 30, 16, 2, "#555863");
  fill(16, 48, 16, 16, "#373a9b");
  fill(16, 62, 16, 2, "#555863");

  return c.toDataURL("image/png");
}

/** Generates a 64x32 Minecraft cape PNG texture matching the selected cosmic cape style */
function buildProceduralCape(capeId: string, auraColor: string): string {
  const c = document.createElement("canvas");
  c.width = 64;
  c.height = 32;
  const ctx = c.getContext("2d")!;

  ctx.fillStyle = "#080912";
  ctx.fillRect(0, 0, 64, 32);

  if (capeId === "void_nebula") {
    const grad = ctx.createLinearGradient(1, 1, 11, 17);
    grad.addColorStop(0, "#190b33");
    grad.addColorStop(0.5, auraColor || "#a855f7");
    grad.addColorStop(1, "#090a14");
    ctx.fillStyle = grad;
    ctx.fillRect(1, 1, 10, 16);

    ctx.fillStyle = "#ffffff";
    ctx.fillRect(3, 4, 1, 1);
    ctx.fillRect(8, 7, 1, 1);
    ctx.fillRect(5, 11, 2, 2);
    ctx.fillStyle = "#e9d5ff";
    ctx.fillRect(4, 12, 4, 1);
    ctx.fillRect(5, 10, 1, 4);
  } else if (capeId === "galactic_prism") {
    const grad = ctx.createLinearGradient(1, 1, 11, 17);
    grad.addColorStop(0, "#38bdf8");
    grad.addColorStop(0.5, "#a855f7");
    grad.addColorStop(1, "#f472b6");
    ctx.fillStyle = grad;
    ctx.fillRect(1, 1, 10, 16);
    ctx.fillStyle = "rgba(10,12,24,0.65)";
    ctx.fillRect(2, 2, 8, 14);
    ctx.fillStyle = "#e0f2fe";
    ctx.fillRect(5, 4, 2, 10);
    ctx.fillRect(3, 7, 6, 2);
  } else if (capeId === "ender_crown") {
    ctx.fillStyle = "#11091d";
    ctx.fillRect(1, 1, 10, 16);
    ctx.strokeStyle = auraColor || "#a855f7";
    ctx.strokeRect(1.5, 1.5, 9, 15);
    ctx.fillStyle = "#facc15";
    ctx.fillRect(3, 5, 1, 3);
    ctx.fillRect(5, 4, 2, 4);
    ctx.fillRect(8, 5, 1, 3);
    ctx.fillRect(3, 8, 6, 2);
  }

  return c.toDataURL("image/png");
}

function disposeGroup(group: THREE.Object3D) {
  group.traverse((child) => {
    const mesh = child as THREE.Mesh;
    if (mesh.geometry) mesh.geometry.dispose();
    if (mesh.material) {
      if (Array.isArray(mesh.material)) {
        mesh.material.forEach((m) => m.dispose());
      } else {
        mesh.material.dispose();
      }
    }
  });
}

export function SkinViewer3D({
  skinDataUrl,
  slim,
  cosmetics,
  width = 216,
  height = 286,
}: SkinViewer3DProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const viewerRef = useRef<SkinViewer | null>(null);
  const headCosmeticsRef = useRef<THREE.Group | null>(null);
  const bodyCosmeticsRef = useRef<THREE.Group | null>(null);
  const auraGroupRef = useRef<THREE.Group | null>(null);

  const [autoRotate, setAutoRotate] = useState(true);
  const [walking, setWalking] = useState(true);

  // Initialize SkinViewer once
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    const viewer = new SkinViewer({
      canvas,
      width,
      height,
      skin: buildFallbackSteveSkin(),
    });

    viewer.controls.enableRotate = true;
    viewer.controls.enableZoom = true;
    viewer.controls.enablePan = false;
    viewer.controls.rotateSpeed = 0.85;
    viewer.autoRotate = true;
    viewer.autoRotateSpeed = 0.85;
    viewer.zoom = 0.88;
    viewer.fov = 38;
    viewer.animation = new WalkingAnimation();
    viewer.animation.speed = 0.65;

    // Gentle rim & ambient lighting for cosmic glow
    viewer.globalLight.intensity = 1.9;
    viewer.cameraLight.intensity = 1.6;

    const headGroup = new THREE.Group();
    const bodyGroup = new THREE.Group();
    const auraGroup = new THREE.Group();
    viewer.playerObject.skin.head.add(headGroup);
    viewer.playerObject.skin.body.add(bodyGroup);
    viewer.playerObject.add(auraGroup);

    viewerRef.current = viewer;
    headCosmeticsRef.current = headGroup;
    bodyCosmeticsRef.current = bodyGroup;
    auraGroupRef.current = auraGroup;

    let rafId = 0;
    const start = performance.now();
    const tick = (now: number) => {
      const t = (now - start) * 0.001;
      if (auraGroupRef.current) {
        auraGroupRef.current.rotation.y = t * 0.9;
      }
      if (bodyCosmeticsRef.current) {
        const leftWing = bodyCosmeticsRef.current.getObjectByName("wingLeft");
        const rightWing = bodyCosmeticsRef.current.getObjectByName("wingRight");
        if (leftWing && rightWing) {
          const flap = Math.sin(t * 2.4) * 0.14;
          leftWing.rotation.y = -0.35 - flap;
          rightWing.rotation.y = 0.35 + flap;
        }
      }
      rafId = requestAnimationFrame(tick);
    };
    rafId = requestAnimationFrame(tick);

    return () => {
      cancelAnimationFrame(rafId);
      disposeGroup(headGroup);
      disposeGroup(bodyGroup);
      disposeGroup(auraGroup);
      viewer.dispose();
      viewerRef.current = null;
    };
  }, [width, height]);

  // Update Skin Texture & Model (default vs slim)
  useEffect(() => {
    const viewer = viewerRef.current;
    if (!viewer) return;
    const src = skinDataUrl || buildFallbackSteveSkin();
    viewer.loadSkin(src, { model: slim ? "slim" : "default" }).catch(() => {});
  }, [skinDataUrl, slim]);

  // Update Auto-Rotate & Animation toggles
  useEffect(() => {
    const viewer = viewerRef.current;
    if (!viewer) return;
    viewer.autoRotate = autoRotate;
  }, [autoRotate]);

  useEffect(() => {
    const viewer = viewerRef.current;
    if (!viewer) return;
    if (walking) {
      const anim = new WalkingAnimation();
      anim.speed = 0.65;
      viewer.animation = anim;
    } else {
      viewer.animation = new IdleAnimation();
    }
  }, [walking]);

  // Update 3D Capes, Wings, Hats, and Aura Cosmetics
  useEffect(() => {
    const viewer = viewerRef.current;
    const headGroup = headCosmeticsRef.current;
    const bodyGroup = bodyCosmeticsRef.current;
    const auraGroup = auraGroupRef.current;
    if (!viewer || !headGroup || !bodyGroup || !auraGroup) return;

    // Clear previous 3D meshes
    disposeGroup(headGroup);
    headGroup.clear();
    disposeGroup(bodyGroup);
    bodyGroup.clear();
    disposeGroup(auraGroup);
    auraGroup.clear();

    if (!cosmetics.enabled) {
      viewer.resetCape();
      return;
    }

    // 1. 3D Cape
    if (cosmetics.cape && cosmetics.cape !== "none") {
      const capeUrl =
        cosmetics.custom_cape_url ||
        buildProceduralCape(cosmetics.cape, cosmetics.aura_color);
      viewer.loadCape(capeUrl).catch(() => {});
    } else {
      viewer.resetCape();
    }

    const accentColor = new THREE.Color(cosmetics.aura_color || "#a855f7");

    // 2. 3D Head Cosmetics
    if (cosmetics.hat === "cosmic_halo") {
      const haloGeo = new THREE.TorusGeometry(4.8, 0.42, 10, 32);
      const haloMat = new THREE.MeshStandardMaterial({
        color: accentColor,
        emissive: accentColor,
        emissiveIntensity: 0.9,
        roughness: 0.2,
      });
      const halo = new THREE.Mesh(haloGeo, haloMat);
      halo.position.set(0, 6.2, 0);
      halo.rotation.x = Math.PI / 2 - 0.14;
      headGroup.add(halo);
    } else if (cosmetics.hat === "obsidian_crown") {
      const baseMat = new THREE.MeshStandardMaterial({
        color: 0x1a1528,
        roughness: 0.45,
        metalness: 0.5,
      });
      const gemMat = new THREE.MeshStandardMaterial({
        color: accentColor,
        emissive: accentColor,
        emissiveIntensity: 0.95,
      });
      const band = new THREE.Mesh(new THREE.BoxGeometry(8.8, 1.4, 8.8), baseMat);
      band.position.set(0, 4.7, 0);
      headGroup.add(band);

      const spikePositions: [number, number][] = [
        [-3.2, -3.2],
        [0, -3.6],
        [3.2, -3.2],
        [-3.6, 0],
        [3.6, 0],
        [-3.2, 3.2],
        [0, 3.6],
        [3.2, 3.2],
      ];
      spikePositions.forEach(([sx, sz], idx) => {
        const h = idx % 2 === 1 ? 2.4 : 1.7;
        const spike = new THREE.Mesh(
          new THREE.BoxGeometry(1.3, h, 1.3),
          idx % 2 === 1 ? gemMat : baseMat
        );
        spike.position.set(sx, 5.4 + h / 2, sz);
        headGroup.add(spike);
      });
    }

    // 3. 3D Back Wings
    if (cosmetics.wings === "void_wings" || cosmetics.wings === "starlight_elytra") {
      const isStarlight = cosmetics.wings === "starlight_elytra";
      const wingMat = new THREE.MeshStandardMaterial({
        color: isStarlight ? 0xe0f2fe : accentColor,
        emissive: isStarlight ? new THREE.Color(0x7dd3fc) : accentColor,
        emissiveIntensity: 0.55,
        transparent: true,
        opacity: 0.82,
        side: THREE.DoubleSide,
      });

      const makeWing = (side: -1 | 1) => {
        const pivot = new THREE.Group();
        pivot.name = side === -1 ? "wingLeft" : "wingRight";
        pivot.position.set(side * 1.4, 2.5, -2.5);

        const blade1 = new THREE.Mesh(new THREE.BoxGeometry(8.5, 11.5, 0.45), wingMat);
        blade1.position.set(side * 5.2, -1.5, -0.6);
        blade1.rotation.z = side * -0.26;
        pivot.add(blade1);

        const blade2 = new THREE.Mesh(new THREE.BoxGeometry(5.5, 7.2, 0.35), wingMat);
        blade2.position.set(side * 9.2, 1.2, -0.8);
        blade2.rotation.z = side * -0.45;
        pivot.add(blade2);

        return pivot;
      };

      bodyGroup.add(makeWing(-1));
      bodyGroup.add(makeWing(1));
    }

    // 4. 3D Cosmic Aura Base Ring & Orbiting Energy Motes
    const ringGeo = new THREE.RingGeometry(8.4, 9.4, 48);
    const ringMat = new THREE.MeshBasicMaterial({
      color: accentColor,
      transparent: true,
      opacity: 0.42,
      side: THREE.DoubleSide,
    });
    const ring = new THREE.Mesh(ringGeo, ringMat);
    ring.rotation.x = -Math.PI / 2;
    ring.position.y = -15.8;
    auraGroup.add(ring);

    const moteMat = new THREE.MeshBasicMaterial({
      color: 0xf3e8ff,
    });
    for (let i = 0; i < 6; i++) {
      const a = (i / 6) * Math.PI * 2;
      const mote = new THREE.Mesh(new THREE.BoxGeometry(0.75, 0.75, 0.75), moteMat);
      mote.position.set(Math.cos(a) * 9.5, -13.5 + (i % 3) * 6, Math.sin(a) * 9.5);
      auraGroup.add(mote);
    }
  }, [cosmetics]);

  function handleResetCamera() {
    const viewer = viewerRef.current;
    if (!viewer) return;
    viewer.controls.reset();
    viewer.zoom = 0.88;
  }

  return (
    <div className="skin-3d-stage">
      <canvas
        ref={canvasRef}
        style={{
          width: `${width}px`,
          height: `${height}px`,
          cursor: "grab",
          display: "block",
        }}
      />

      <div className="skin-3d-hint">Arraste 360° • Scroll zoom</div>

      <div className="skin-3d-controls">
        <button
          type="button"
          className={`skin-ctrl-btn ${autoRotate ? "active" : ""}`}
          title="Alternar rotação automática"
          onClick={() => setAutoRotate((r) => !r)}
        >
          <RefreshCw size={11} /> Girar
        </button>
        <button
          type="button"
          className={`skin-ctrl-btn ${walking ? "active" : ""}`}
          title="Alternar animação andando / parado"
          onClick={() => setWalking((w) => !w)}
        >
          {walking ? <Pause size={11} /> : <Play size={11} />}
          {walking ? "Andar" : "Parado"}
        </button>
        <button
          type="button"
          className="skin-ctrl-btn"
          title="Resetar câmera"
          onClick={handleResetCamera}
        >
          <RotateCcw size={11} />
        </button>
      </div>
    </div>
  );
}
