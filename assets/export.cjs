// Run with Node and sharp installed. No Android or Windows build dependencies.
const fs = require('node:fs')
const path = require('node:path')
const sharp = require('sharp')
const source = path.join(__dirname,'icon.png')
function write(file,data){
  const dest = path.resolve(__dirname,file)
  fs.mkdirSync(path.dirname(dest),{recursive:true})
  fs.writeFileSync(dest,data)
}
const res='../android/app/src/main/res/'
async function render(size){
  return sharp(source).resize(size,size).png().toBuffer()
}
async function ico(sizes){
  const header=Buffer.alloc(6+16*sizes.length)
  header.writeUInt16LE(1,2)
  header.writeUInt16LE(sizes.length,4)
  let offset=header.length
  const parts=[header]
  for(const [i,size] of sizes.entries()){
    const png=await render(size)
    const pos=6+16*i
    header[pos]=header[pos+1]=size%256
    header.writeUInt16LE(1,pos+4)
    header.writeUInt16LE(32,pos+6)
    header.writeUInt32LE(png.length,pos+8)
    header.writeUInt32LE(offset,pos+12)
    parts.push(png)
    offset+=png.length
  }
  return Buffer.concat(parts)
}
// Pre-render the soft reflections so older tablets need no runtime blur.
async function reflections(panel){
  const rays = panel
    ? [[90,50,-32,240,46,.5],[500,0,0,220,16,.6],[910,164,-22,240,32,.65],[570,550,0,300,24,.6]]
    : [[914,0,30,130,20,.95],[895,75,30,230,45,.56],[45,550,26,200,37,.62],[80,620,26,160,18,.38]]
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="${panel?550:625}">
    <radialGradient id="light">
      <stop stop-color="#fff"/><stop offset=".25" stop-color="#bcc5d2" stop-opacity=".66"/>
      <stop offset="1" stop-color="#8a95a8" stop-opacity="0"/>
    </radialGradient>
    <rect width="100%" height="100%" fill="${panel?'#0d0e11':'black'}"/>
    ${rays.map(([x,y,a,w,h,o])=>`<g transform="translate(${x} ${y}) rotate(${a})" fill="url(#light)">
      <ellipse rx="${w*1.6}" ry="${h*3}" opacity="${o*.42}"/>
      <ellipse rx="${w}" ry="${h}" opacity="${o}"/>
    </g>`).join('')}</svg>`
  return sharp(Buffer.from(svg)).webp({quality:94}).toBuffer()
}
async function main(){
  const art=res+'drawable-nodpi/'
  write(art+'display_screens.webp',await sharp(path.join(__dirname,'windows/screens.png'))
    .resize(840).webp({quality:92}).toBuffer())
  write(art+'reflections.webp',await reflections(false))
  write(art+'panel.webp',await reflections(true))
  write(res+'drawable-nodpi/display_mark.png',await render(384))
  write(res+'drawable-nodpi/display_foreground.png',await sharp(source).resize(300,300)
    .extend({top:66,left:66,bottom:66,right:66,background:'#090909'}).png().toBuffer())
  const app=await ico([16,20,24,32,40,48,64,128,256])
  write('windows/app.ico',app)
  write('windows/tray.ico',await ico([16,20,24,28,32,40,48,64]))
  for(const [density,size] of Object.entries({mdpi:48,hdpi:72,xhdpi:96,xxhdpi:144,xxxhdpi:192})){
    write(res+'mipmap-'+density+'/ic_launcher.png',await render(size))
  }
}
main().catch(error=>{console.error(error);process.exitCode=1})
