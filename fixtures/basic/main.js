const { app, BrowserWindow, ipcMain } = require('electron');
app.whenReady().then(() => new BrowserWindow({ width: 800, height: 600 }));
ipcMain.handle('ping', () => 'pong');
