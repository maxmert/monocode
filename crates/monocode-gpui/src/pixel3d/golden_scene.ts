// The golden scene for monocode's Rust port of pixel3d: every builder and
// transform once, rendered by anser's TypeScript engine.
import { blob, build, hash, profile, rod, solid, surface, tube } from "./fields.ts";
import { addBall, around, chain, inflate, mirrorZ, rotX, rotY, rotZ, scale, translate } from "./voxels.ts";
import { createRaster } from "./raster.ts";

const body = blob(0, 0, 0, { back: 6, front: 7, top: 5, bottom: 4, side: 5, pear: 0.3 }, [2.6, 2]);
const torso = build((b) =>
  solid(b, body, [-8, 9, -7, 6, -7, 7], (x, y, z, _nx, ny) =>
    ny > 0.5 ? 1 : hash(Math.floor(x), Math.floor(y), Math.floor(z)) > 0.8 ? 2 : 0,
  ),
);
const arm = build((b) =>
  solid(b, tube(0, 8, profile([[0, 1.6], [4, 1.1], [8, 1.4]]), { y: 1, z: 0.8 }), [-2, 10, -3, 3, -3, 3], () => 0),
);
const stick = build((b) => rod(b, [0, 0, 0], [6, -4, 2], 0.9, (t) => (t < 0.5 ? 3 : 1)));
const ball = build((b) => addBall(b, 0, 0, 0, 1.4, 4));
let earDepth = 0;
const ear = build((b) => {
  const at = inflate(b, ["..AA.", ".AAAA", "AABAA", ".AAA."], {
    x: -2.5,
    y: -2,
    thickness: 1.5,
    round: 1.5,
    sub: 2,
    material: (ch) => (ch === "A" ? 0 : 5),
  });
  earDepth = at(0.2, 0.4);
});
const farEar = mirrorZ(ear);

const r = createRaster(56, 50, 28, 26);
r.draw(torso, chain(rotY(-0.7), rotZ(0.15)));
r.draw(arm, chain(translate(4, 1, 3), rotY(-0.7), rotZ(0.9)));
r.draw(stick, chain(around(0, 0, 0, rotX(0.4)), translate(-6, 2, -2)));
r.draw(ball, translate(-1.5, -2, 4.6));
r.draw(ear, chain(translate(2, -6, 0), rotY(-0.3), scale(1.2, 1.2, 1)));
r.draw(farEar, chain(translate(-2, -6, 0), rotY(-0.3)));
const cells = r.shade({
  materials: "ABCDke",
  flat: new Set([4]),
  noOutline: new Set(["e"]),
  outline: { light: "ol", dark: "od" },
});

console.log(
  JSON.stringify({
    width: 56,
    height: 50,
    points: [torso.n, arm.n, stick.n, ball.n, ear.n],
    surface: [surface(body, 0, 0, 0, 1, 0, 0), surface(body, 0, 0, 0, 0, -1, 0), surface(body, 0, 0, 0, 0.6, 0.8, 0)],
    earDepth,
    hash: [hash(3, -7, 11), hash(-120, 45), hash(0, 0, 0)],
    cells,
  }),
);
