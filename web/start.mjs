if (!window.playgroundFiles) {
  window.playgroundFiles = {
    download(name, bytes) {
      const url = URL.createObjectURL(new Blob([bytes], {type: 'application/octet-stream'}));
      const link = document.createElement('a');
      link.href = url;
      link.download = name;
      link.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
    },
  };
}

try {
  const bindings = await import('./pixelcraft.js');
  await bindings.default();
  window.wasmBindings = bindings;
} catch (error) {
  const loading = document.getElementById('pixelcraft_loading');
  loading.textContent = 'PixelCraft could not start. ' + error.message;
  loading.setAttribute('data-start-error', '');
}
