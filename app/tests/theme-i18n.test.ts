import {describe,expect,it} from 'vitest'
import {readFileSync,readdirSync} from 'node:fs'
import {dirname,resolve} from 'node:path'
import {colors,radii,fonts,terminalThemes} from '../src/theme/tokens'
import {es} from '../src/locales/es'
import {errorCodes} from '../src/api'
function luminance(hex:string){const values=hex.slice(1).match(/../g)!.map(x=>parseInt(x,16)/255).map(x=>x<=.04045?x/12.92:((x+.055)/1.055)**2.4);return values[0]!*.2126+values[1]!*.7152+values[2]!*.0722}
function contrast(a:string,b:string){const x=luminance(a),y=luminance(b);return (Math.max(x,y)+.05)/(Math.min(x,y)+.05)}
describe('design and translation invariants',()=>{
 it('has actionable Spanish translations for every backend error code',()=>{for(const code of errorCodes){expect(es.errors[code],code).toBeTruthy();expect(es.errors[code].length).toBeGreaterThan(20)}})
 it('keeps primary button and body text above AA contrast in both modes',()=>{expect(contrast(colors.ink,colors.primary[400])).toBeGreaterThan(4.5);expect(contrast(colors.ink,colors.primaryDark)).toBeGreaterThan(4.5);expect(contrast(colors.surface[500],colors.surface[0])).toBeGreaterThan(4.5);expect(contrast(colors.surface[400],colors.surface[950])).toBeGreaterThan(4.5)})
 it('centralizes literal colors, fonts, radii and terminal themes',()=>{
 const walk=(dir:string):string[]=>readdirSync(dir,{withFileTypes:true}).flatMap(p=>p.isDirectory()?walk(resolve(dir,p.name)):[resolve(dir,p.name)])
 const root=resolve('src'),brand=resolve('src/assets/brand');const violations=walk(root).filter(p=>!p.includes('/theme/')&&!(dirname(p)===brand&&p.endsWith('.svg'))&&/\.(ts|vue|css|svg)$/.test(p)&&/#[\da-fA-F]{3}(?:[\da-fA-F]{3})?(?:[\da-fA-F]{2})?\b/.test(readFileSync(p,'utf8')))
 expect(violations).toEqual([]);expect(radii.control).toBe('8px');expect(radii.card).toBe('12px');expect(fonts.ui).toContain('Nunito Sans');expect(Object.keys(terminalThemes).length).toBeGreaterThanOrEqual(3);expect(terminalThemes['zibuu-night']?.red).toBe(colors.danger)
 })
})
