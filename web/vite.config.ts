import { defineConfig } from 'vite'

export default defineConfig({
  server: {
    host: true,
    allowedHosts: ['missileserv.lan'],
    proxy: {
      '/ws': {
        target: 'ws://127.0.0.1:7681',
        ws: true,
      },
    },
  },
})
