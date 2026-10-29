import { createRouter, createWebHashHistory } from 'vue-router'

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', name: 'dashboard', component: () => import('./views/Dashboard.vue') },
    { path: '/services', name: 'services', component: () => import('./views/Services.vue') },
    { path: '/sites', name: 'sites', component: () => import('./views/Sites.vue') },
    { path: '/projects', name: 'projects', component: () => import('./views/Projects.vue') },
    { path: '/ports', name: 'ports', component: () => import('./views/Ports.vue') },
    { path: '/hosts', name: 'hosts', component: () => import('./views/Hosts.vue') },
    { path: '/crontab', name: 'crontab', component: () => import('./views/Crontab.vue') },
    { path: '/tools', name: 'tools', component: () => import('./views/Tools.vue') },
    { path: '/envs', name: 'envs', component: () => import('./views/EnvView.vue') },
    { path: '/checkup', name: 'checkup', component: () => import('./views/Checkup.vue') },
    { path: '/settings', name: 'settings', component: () => import('./views/Settings.vue') }
  ]
})

export default router
