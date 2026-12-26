// Minimal ISO 18004 QR Code (Versions 1-5, ECC Level L, Byte mode, up to 106 UTF-8 bytes).
const SPECS: [number, number, number, number][] = [
  // [size, dataCodewords, ecCodewords, alignmentCenter (0 = none)]
  [21, 19, 7, 0],
  [25, 34, 10, 18],
  [29, 55, 15, 22],
  [33, 80, 20, 26],
  [37, 108, 26, 30],
];

// Format info bits (15-bit BCH + XOR 0x5412) for ECC Level L (01) and masks 0..7
const FORMAT_L = [
  0x77c4, 0x72f3, 0x7daa, 0x789d, 0x662f, 0x6318, 0x6c41, 0x6976,
];

function gfMul(a: number, b: number): number {
  let r = 0;
  for (let i = 0; i < 8; i++) {
    if (b & 1) r ^= a;
    const hi = a & 0x80;
    a = (a << 1) & 0xff;
    if (hi) a ^= 0x1d;
    b >>= 1;
  }
  return r;
}

function rsEncode(data: number[], ecLen: number): number[] {
  let gen = [1];
  let root = 1;
  for (let i = 0; i < ecLen; i++) {
    const next = new Array<number>(gen.length + 1).fill(0);
    for (let j = 0; j < gen.length; j++) {
      next[j] ^= gen[j];
      next[j + 1] ^= gfMul(gen[j], root);
    }
    gen = next;
    root = gfMul(root, 2);
  }
  const rem = new Array<number>(ecLen).fill(0);
  for (const byte of data) {
    const factor = byte ^ rem[0];
    rem.shift();
    rem.push(0);
    for (let j = 0; j < ecLen; j++) rem[j] ^= gfMul(gen[j + 1], factor);
  }
  return rem;
}

export function qrMatrix(text: string): boolean[][] | null {
  const bytes = Array.from(new TextEncoder().encode(text));
  const spec = SPECS.find(([, dataCw]) => bytes.length + 2 <= dataCw);
  if (!spec) return null;
  const [size, dataCw, ecCw, align] = spec;

  // Build bit stream: mode 0100 (byte), 8-bit length, payload, terminator, pad bytes
  const bits: number[] = [];
  const push = (v: number, len: number) => {
    for (let i = len - 1; i >= 0; i--) bits.push((v >> i) & 1);
  };
  push(0b0100, 4);
  push(bytes.length, 8);
  for (const b of bytes) push(b, 8);
  for (let i = 0; i < 4 && bits.length < dataCw * 8; i++) bits.push(0);
  while (bits.length % 8 !== 0) bits.push(0);

  const data: number[] = [];
  for (let i = 0; i < bits.length; i += 8) {
    let b = 0;
    for (let j = 0; j < 8; j++) b = (b << 1) | bits[i + j];
    data.push(b);
  }
  for (let i = 0; data.length < dataCw; i++) data.push(i % 2 === 0 ? 0xec : 0x11);
  const codewords = [...data, ...rsEncode(data, ecCw)];

  // Prepare matrix and reserved mask
  const mat = Array.from({ length: size }, () => new Array<boolean>(size).fill(false));
  const res = Array.from({ length: size }, () => new Array<boolean>(size).fill(false));
  const set = (r: number, c: number, v: boolean) => {
    mat[r][c] = v;
    res[r][c] = true;
  };

  // Finder patterns + separators
  const finder = (r0: number, c0: number) => {
    for (let r = -1; r <= 7; r++) {
      for (let c = -1; c <= 7; c++) {
        const rr = r0 + r, cc = c0 + c;
        if (rr < 0 || rr >= size || cc < 0 || cc >= size) continue;
        const on =
          r >= 0 && r <= 6 && c >= 0 && c <= 6 &&
          (r === 0 || r === 6 || c === 0 || c === 6 || (r >= 2 && r <= 4 && c >= 2 && c <= 4));
        set(rr, cc, on);
      }
    }
  };
  finder(0, 0);
  finder(0, size - 7);
  finder(size - 7, 0);

  // Alignment pattern (v2..v5)
  if (align) {
    for (let r = -2; r <= 2; r++) {
      for (let c = -2; c <= 2; c++) {
        set(align + r, align + c, Math.max(Math.abs(r), Math.abs(c)) !== 1);
      }
    }
  }

  // Timing patterns
  for (let i = 8; i < size - 8; i++) {
    set(6, i, i % 2 === 0);
    set(i, 6, i % 2 === 0);
  }

  // Reserve format info cells + dark module
  for (let i = 0; i < 9; i++) {
    if (i !== 6) {
      res[8][i] = true;
      res[i][8] = true;
    }
  }
  for (let i = 0; i < 8; i++) {
    res[8][size - 1 - i] = true;
    res[size - 1 - i][8] = true;
  }
  set(size - 8, 8, true);

  // Place data + EC bits in zigzag order with mask 0 ((r + c) % 2 === 0)
  const stream: number[] = [];
  for (const cw of codewords) {
    for (let i = 7; i >= 0; i--) stream.push((cw >> i) & 1);
  }
  let idx = 0;
  let up = true;
  for (let col = size - 1; col > 0; col -= 2) {
    if (col === 6) col--;
    for (let step = 0; step < size; step++) {
      const r = up ? size - 1 - step : step;
      for (let dx = 0; dx < 2; dx++) {
        const c = col - dx;
        if (res[r][c]) continue;
        const bit = idx < stream.length ? stream[idx++] : 0;
        mat[r][c] = (bit ^ ((r + c) % 2 === 0 ? 1 : 0)) === 1;
      }
    }
    up = !up;
  }

  // Write format info for ECC L + mask 0
  const fmt = FORMAT_L[0];
  for (let i = 0; i < 15; i++) {
    const bit = ((fmt >> i) & 1) === 1;
    // Copy 1 (around top-left)
    if (i < 6) mat[i][8] = bit;
    else if (i < 8) mat[i + 1][8] = bit;
    else if (i === 8) mat[8][7] = bit;
    else mat[8][14 - i] = bit;
    // Copy 2 (top-right and bottom-left)
    if (i < 8) mat[8][size - 1 - i] = bit;
    else mat[size - 15 + i][8] = bit;
  }

  return mat;
}
