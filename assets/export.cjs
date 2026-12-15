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
async function main(){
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
