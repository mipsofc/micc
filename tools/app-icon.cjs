const { Resvg } = require('@resvg/resvg-js')
const fs = require('node:fs')
const sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
const header = Buffer.alloc(6 + sizes.length * 16)
header.writeUInt16LE(1, 2)
header.writeUInt16LE(sizes.length, 4)
let offset = header.length
const images = sizes.map((size, i) => {
  const bars = [12, 26, 40, 24, 12].map((h, j) =>
    `<rect x="${11+j*9}" y="${32-h/2}" width="6" height="${h}" rx="3" fill="${j===2?'#ff8192':'#fff'}"/>`).join('')
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="${size}" height="${size}">
    <rect x="1" y="1" width="62" height="62" rx="15" fill="#181b20" stroke="#535962" stroke-width="1.5"/>
    ${bars}</svg>`
  const png = new Resvg(svg).render().asPng()
  const entry = 6 + i * 16
  header[entry] = header[entry+1] = size % 256
  header.writeUInt16LE(1, entry+4)
  header.writeUInt16LE(32, entry+6)
  header.writeUInt32LE(png.length, entry+8)
  header.writeUInt32LE(offset, entry+12)
  offset += png.length
  return png
})
fs.writeFileSync('Micc.ico', Buffer.concat([header, ...images]))
