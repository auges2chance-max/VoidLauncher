import { useEffect, useRef } from "react";
import blackholeBg from "../assets/blackhole-bg.png";
import type { NavTab } from "./TopBar";

interface CosmicCanvasProps {
  activeTab: NavTab;
}

interface DiskParticle {
  angle: number;
  radius: number;
  speed: number;
  size: number;
  alpha: number;
  hue: "white" | "lavender" | "violet";
  yJitter: number;
}

interface StarParticle {
  x: number;
  y: number;
  size: number;
  baseAlpha: number;
  phase: number;
  speed: number;
  depth: number;
  glint: boolean;
}

interface FloatingCube {
  orbitAngle: number;
  orbitRx: number;
  orbitRy: number;
  orbitSpeed: number;
  size: number;
  rot: number;
  rotSpeed: number;
  alpha: number;
  bobPhase: number;
}

// Verified native dimensions & black hole core geometry of blackhole-bg.png
const IMG_W = 1344;
const IMG_H = 756;
const BH_U = 0.7068;
const BH_V = 0.5046;
const BH_R_OVER_H = 0.1898;
const DISK_TILT = -0.34; // ~ -19.5 deg matching the diagonal accretion belt

export function CosmicCanvas({ activeTab }: CosmicCanvasProps) {
  const bgRef = useRef<HTMLDivElement | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const mouseTarget = useRef({ x: 0, y: 0 });
  const mouseSmooth = useRef({ x: 0, y: 0 });

  useEffect(() => {
    const onMove = (e: MouseEvent) => {
      const nx = (e.clientX / Math.max(1, window.innerWidth) - 0.5) * 2;
      const ny = (e.clientY / Math.max(1, window.innerHeight) - 0.5) * 2;
      mouseTarget.current = { x: nx, y: ny };
    };
    window.addEventListener("mousemove", onMove, { passive: true });
    return () => window.removeEventListener("mousemove", onMove);
  }, []);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let width = 1200;
    let height = 700;
    let dpr = Math.min(window.devicePixelRatio || 1, 2);

    const resize = () => {
      const rect = canvas.getBoundingClientRect();
      width = Math.max(320, rect.width);
      height = Math.max(240, rect.height);
      dpr = Math.min(window.devicePixelRatio || 1, 2);
      canvas.width = Math.floor(width * dpr);
      canvas.height = Math.floor(height * dpr);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };
    resize();

    const ro = new ResizeObserver(resize);
    ro.observe(canvas);

    // Relativistic accretion disk particles orbiting in true 3D depth around the event horizon
    const diskParticles: DiskParticle[] = Array.from({ length: 240 }, (_, idx) => {
      const isInner = idx < 120;
      const radius = isInner
        ? 0.24 + Math.random() * 0.26
        : 0.48 + Math.random() * 0.52;
      const hues: DiskParticle["hue"][] = ["white", "lavender", "violet"];
      return {
        angle: Math.random() * Math.PI * 2,
        radius,
        speed: (0.0028 + Math.random() * 0.0038) / Math.pow(radius, 0.85),
        size: isInner ? 0.9 + Math.random() * 1.35 : 0.7 + Math.random() * 1.15,
        alpha: isInner ? 0.42 + Math.random() * 0.46 : 0.16 + Math.random() * 0.34,
        hue: hues[idx % 3],
        yJitter: (Math.random() - 0.5) * 0.045,
      };
    });

    // Multi-depth twinkling starfield + 4-point glints
    const stars: StarParticle[] = Array.from({ length: 150 }, (_, idx) => ({
      x: Math.random(),
      y: Math.random(),
      size: idx < 8 ? 2.8 + Math.random() * 2.4 : 0.65 + Math.random() * 1.15,
      baseAlpha: idx < 8 ? 0.58 + Math.random() * 0.34 : 0.22 + Math.random() * 0.55,
      phase: Math.random() * Math.PI * 2,
      speed: 0.7 + Math.random() * 1.9,
      depth: 0.4 + Math.random() * 0.9,
      glint: idx < 8,
    }));

    // Subtle drifting violet 3D wireframe/glass cubes orbiting outside the event horizon
    const cubes: FloatingCube[] = [
      { orbitAngle: 2.35, orbitRx: 0.44, orbitRy: 0.27, orbitSpeed: 0.00052, size: 30, rot: 0.2, rotSpeed: 0.003, alpha: 0.3, bobPhase: 0.4 },
      { orbitAngle: 3.15, orbitRx: 0.54, orbitRy: 0.31, orbitSpeed: 0.0004, size: 17, rot: 1.1, rotSpeed: -0.004, alpha: 0.23, bobPhase: 1.7 },
      { orbitAngle: 0.75, orbitRx: 0.36, orbitRy: 0.24, orbitSpeed: 0.00068, size: 13, rot: 0.7, rotSpeed: 0.005, alpha: 0.26, bobPhase: 2.9 },
      { orbitAngle: 4.85, orbitRx: 0.46, orbitRy: 0.29, orbitSpeed: 0.00048, size: 21, rot: 2.4, rotSpeed: -0.0032, alpha: 0.25, bobPhase: 4.1 },
      { orbitAngle: 5.7, orbitRx: 0.33, orbitRy: 0.23, orbitSpeed: 0.00072, size: 11, rot: 0.4, rotSpeed: 0.006, alpha: 0.28, bobPhase: 5.2 },
      { orbitAngle: 1.55, orbitRx: 0.5, orbitRy: 0.33, orbitSpeed: 0.00036, size: 16, rot: 1.9, rotSpeed: -0.0035, alpha: 0.21, bobPhase: 0.9 },
      { orbitAngle: 3.9, orbitRx: 0.41, orbitRy: 0.25, orbitSpeed: 0.00056, size: 14, rot: 2.8, rotSpeed: 0.0042, alpha: 0.24, bobPhase: 3.4 },
    ];

    let rafId = 0;
    const startTime = performance.now();

    const drawGlint = (x: number, y: number, r: number, alpha: number) => {
      ctx.save();
      ctx.translate(x, y);
      ctx.fillStyle = `rgba(226, 220, 255, ${alpha})`;
      ctx.beginPath();
      ctx.moveTo(0, -r * 2.1);
      ctx.quadraticCurveTo(r * 0.18, -r * 0.18, r * 2.1, 0);
      ctx.quadraticCurveTo(r * 0.18, r * 0.18, 0, r * 2.1);
      ctx.quadraticCurveTo(-r * 0.18, r * 0.18, -r * 2.1, 0);
      ctx.quadraticCurveTo(-r * 0.18, -r * 0.18, 0, -r * 2.1);
      ctx.closePath();
      ctx.fill();
      ctx.restore();
    };

    const drawIsometricCube = (
      x: number,
      y: number,
      s: number,
      rot: number,
      alpha: number
    ) => {
      ctx.save();
      ctx.translate(x, y);
      ctx.rotate(rot);

      const dx = s * 0.86;
      const dy = s * 0.5;

      ctx.fillStyle = `rgba(168, 85, 247, ${(alpha * 0.35).toFixed(3)})`;
      ctx.beginPath();
      ctx.moveTo(0, -s);
      ctx.lineTo(dx, -dy);
      ctx.lineTo(0, 0);
      ctx.lineTo(-dx, -dy);
      ctx.closePath();
      ctx.fill();

      ctx.fillStyle = `rgba(126, 34, 206, ${(alpha * 0.25).toFixed(3)})`;
      ctx.beginPath();
      ctx.moveTo(-dx, -dy);
      ctx.lineTo(0, 0);
      ctx.lineTo(0, s);
      ctx.lineTo(-dx, dy);
      ctx.closePath();
      ctx.fill();

      ctx.fillStyle = `rgba(192, 132, 252, ${(alpha * 0.2).toFixed(3)})`;
      ctx.beginPath();
      ctx.moveTo(dx, -dy);
      ctx.lineTo(dx, dy);
      ctx.lineTo(0, s);
      ctx.lineTo(0, 0);
      ctx.closePath();
      ctx.fill();

      ctx.strokeStyle = `rgba(216, 180, 254, ${(alpha * 0.95).toFixed(3)})`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(0, -s);
      ctx.lineTo(dx, -dy);
      ctx.lineTo(dx, dy);
      ctx.lineTo(0, s);
      ctx.lineTo(-dx, dy);
      ctx.lineTo(-dx, -dy);
      ctx.closePath();
      ctx.moveTo(-dx, -dy);
      ctx.lineTo(0, 0);
      ctx.lineTo(dx, -dy);
      ctx.moveTo(0, 0);
      ctx.lineTo(0, s);
      ctx.stroke();

      ctx.restore();
    };

    const cosTilt = Math.cos(DISK_TILT);
    const sinTilt = Math.sin(DISK_TILT);

    const drawDiskPass = (
      cx: number,
      cy: number,
      horizonR: number,
      drawH: number,
      isFrontPass: boolean
    ) => {
      const diskScaleX = drawH * 0.85;
      const diskScaleY = horizonR * 0.42;

      for (const p of diskParticles) {
        const sinA = Math.sin(p.angle);
        const isFront = sinA >= 0;
        if (isFront !== isFrontPass) continue;

        const rx = p.radius * diskScaleX;
        const ry = p.radius * diskScaleY;
        const lx = Math.cos(p.angle) * rx;
        const ly = sinA * ry + p.yJitter * drawH;

        const prevAngle = p.angle - p.speed * 3.5;
        const plx = Math.cos(prevAngle) * rx;
        const ply = Math.sin(prevAngle) * ry + p.yJitter * drawH;

        // Transform local tilted disk coords to screen space
        const wx = cx + (lx * cosTilt - ly * sinTilt);
        const wy = cy + (lx * sinTilt + ly * cosTilt);
        const pwx = cx + (plx * cosTilt - ply * sinTilt);
        const pwy = cy + (plx * sinTilt + ply * cosTilt);

        // Occlude back-side particles behind the black hole's pitch-black event horizon
        if (!isFrontPass) {
          const dist = Math.hypot(wx - cx, wy - cy);
          if (dist < horizonR * 1.03) {
            continue;
          }
        }

        const doppler = 0.72 + 0.38 * (-Math.cos(p.angle) * 0.5 + 0.5);
        const depthFade = isFrontPass ? 1.0 : 0.62;
        const a = Math.min(0.94, p.alpha * doppler * depthFade);

        const rgb =
          p.hue === "white"
            ? "255, 255, 255"
            : p.hue === "lavender"
            ? "216, 180, 254"
            : "168, 85, 247";

        ctx.strokeStyle = `rgba(${rgb}, ${a.toFixed(3)})`;
        ctx.lineWidth = p.size;
        ctx.lineCap = "round";
        ctx.beginPath();
        ctx.moveTo(pwx, pwy);
        ctx.lineTo(wx, wy);
        ctx.stroke();
      }
    };

    const render = (now: number) => {
      const t = (now - startTime) * 0.001;

      mouseSmooth.current.x += (mouseTarget.current.x - mouseSmooth.current.x) * 0.045;
      mouseSmooth.current.y += (mouseTarget.current.y - mouseSmooth.current.y) * 0.045;
      const mx = mouseSmooth.current.x;
      const my = mouseSmooth.current.y;

      const driftX = Math.sin(t * 0.18) * 5 - mx * 11;
      const driftY = Math.cos(t * 0.14) * 3.5 - my * 8;
      const breath = 1.045 + Math.sin(t * 0.25) * 0.007;

      if (bgRef.current) {
        bgRef.current.style.transform = `translate3d(${driftX.toFixed(2)}px, ${driftY.toFixed(2)}px, 0) scale(${breath.toFixed(4)})`;
      }

      // Compute exact synchronized black hole center & radius matching CSS cover + transform
      const coverScale = Math.max(width / IMG_W, height / IMG_H);
      const drawW = IMG_W * coverScale * breath;
      const drawH = IMG_H * coverScale * breath;
      const imgLeft = (width - drawW) / 2 + driftX;
      const imgTop = (height - drawH) / 2 + driftY;

      const cx = imgLeft + drawW * BH_U;
      const cy = imgTop + drawH * BH_V;
      const horizonR = drawH * BH_R_OVER_H;

      ctx.clearRect(0, 0, width, height);

      // 1. Twinkling stars + 4-point glints (never inside the black hole's event horizon!)
      for (const star of stars) {
        const sx = star.x * width - mx * 6 * star.depth;
        const sy = star.y * height - my * 4 * star.depth;
        if (Math.hypot(sx - cx, sy - cy) < horizonR * 1.07) {
          continue;
        }

        const twinkle = 0.55 + 0.45 * Math.sin(t * star.speed + star.phase);
        const alpha = star.baseAlpha * twinkle;

        if (star.glint) {
          drawGlint(sx, sy, star.size, alpha);
        } else {
          ctx.fillStyle = `rgba(240, 242, 255, ${alpha.toFixed(3)})`;
          ctx.beginPath();
          ctx.arc(sx, sy, star.size, 0, Math.PI * 2);
          ctx.fill();
        }
      }

      // 2. Soft organic gravitational lensing glow outside the event horizon (zero hard circle stroke)
      const pulse = 0.85 + 0.15 * Math.sin(t * 1.15);
      const outerGlow = ctx.createRadialGradient(
        cx,
        cy,
        horizonR * 0.96,
        cx,
        cy,
        horizonR * 1.95
      );
      outerGlow.addColorStop(0, "rgba(0, 0, 0, 0)");
      outerGlow.addColorStop(0.16, `rgba(216, 180, 254, ${(0.16 * pulse).toFixed(3)})`);
      outerGlow.addColorStop(0.45, `rgba(168, 85, 247, ${(0.09 * pulse).toFixed(3)})`);
      outerGlow.addColorStop(1, "rgba(0, 0, 0, 0)");
      ctx.fillStyle = outerGlow;
      ctx.beginPath();
      ctx.arc(cx, cy, horizonR * 1.95, 0, Math.PI * 2);
      ctx.fill();

      // Advance accretion particles
      for (const p of diskParticles) {
        p.angle += p.speed;
        p.radius -= 0.00028;
        if (p.radius < 0.24) {
          p.radius = 0.74 + Math.random() * 0.26;
        }
      }

      // 3. Back half of accretion disk (occluded behind event horizon)
      drawDiskPass(cx, cy, horizonR, drawH, false);

      // 4. Front half of accretion disk (sweeping cleanly across the front of the black hole)
      drawDiskPass(cx, cy, horizonR, drawH, true);

      // 5. Drifting translucent violet glass cubes orbiting around (never over) the core
      for (const cube of cubes) {
        cube.orbitAngle += cube.orbitSpeed;
        cube.rot += cube.rotSpeed;
        const ox = Math.cos(cube.orbitAngle) * width * cube.orbitRx;
        const oy =
          Math.sin(cube.orbitAngle) * height * cube.orbitRy +
          Math.sin(t * 1.1 + cube.bobPhase) * 6;
        const cubeX = cx + ox;
        const cubeY = cy + oy;
        if (Math.hypot(cubeX - cx, cubeY - cy) < horizonR * 1.15) {
          continue;
        }
        drawIsometricCube(cubeX, cubeY, cube.size, cube.rot, cube.alpha);
      }

      rafId = requestAnimationFrame(render);
    };

    rafId = requestAnimationFrame(render);
    return () => {
      cancelAnimationFrame(rafId);
      ro.disconnect();
    };
  }, []);

  const isPlay = activeTab === "play";

  return (
    <>
      <div
        ref={bgRef}
        className="cosmic-bg"
        style={{
          backgroundImage: `url(${blackholeBg})`,
          opacity: isPlay ? 1 : 0.56,
          transition: "opacity 0.35s ease",
        }}
      />
      <canvas
        ref={canvasRef}
        className="cosmic-canvas"
        style={{
          opacity: isPlay ? 0.98 : 0.55,
          transition: "opacity 0.35s ease",
        }}
      />
      <div
        className="cosmic-vignette"
        style={{
          opacity: isPlay ? 0.84 : 1,
          transition: "opacity 0.35s ease",
        }}
      />
    </>
  );
}
