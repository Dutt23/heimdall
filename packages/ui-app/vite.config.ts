import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// https://vitejs.dev/config/
export default defineConfig({
  plugins: [react()],
  server: {
    port: 3000,
    open: true,
    mimeTypes: {
      'wasm': 'application/wasm'
    }
  },
  optimizeDeps: {
    exclude: ['viewport-wasm']
  }
})
