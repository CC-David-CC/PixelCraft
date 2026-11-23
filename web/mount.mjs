import {mountBinaryStudio} from './binary-studio.mjs';

export function mount(host) {
  const raster = ['.png', '.apng', '.gif', '.bmp', '.jpg', '.jpeg', '.jfif', '.ico', '.pcx', '.qoi', '.tga'];
  return mountBinaryStudio(host, {
    name: 'PixelCraft',
    extension: '.pixel',
    openExtensions: ['.pixel', '.ase', '.aseprite', '.ora', '.psd', '.psb', '.fli', '.flc', ...raster],
    imports: raster,
    multipleProjects: true,
  });
}
