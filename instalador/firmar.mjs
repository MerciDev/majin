// Escribe y firma la lista de una versión: node instalador/firmar.mjs carpeta
// La clave privada llega en MAJIN_FIRMA, desde los secretos de GitHub.
import { createHash, createPrivateKey, createPublicKey, sign } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const carpeta = process.argv[2];
const clave = createPrivateKey(process.env.MAJIN_FIRMA);
const { x, y } = createPublicKey(clave).export({ format: 'jwk' });
const publica = Buffer.concat([Buffer.from(x, 'base64url'), Buffer.from(y, 'base64url')]).toString('base64');
if (publica !== readFileSync('instalador/publica.txt', 'utf8').trim()) throw new Error('La clave no es la que conoce Majin');

const version = readFileSync('Cargo.toml', 'utf8').match(/^version = "(\d+\.\d+\.\d+)"/m)[1];
const archivos = Object.fromEntries(['Majin-windows-x64.zip', 'Majin-windows-x64-setup.exe', 'Majin-macos.dmg'].map(a =>
  [a, createHash('sha256').update(readFileSync(join(carpeta, a))).digest('hex')]));
const lista = Buffer.from(JSON.stringify({ version, archivos }));
writeFileSync(join(carpeta, 'version.json'), lista);
writeFileSync(join(carpeta, 'version.firma'), sign('sha256', lista, { key: clave, dsaEncoding: 'ieee-p1363' }).toString('base64'));
console.log(version, archivos);
