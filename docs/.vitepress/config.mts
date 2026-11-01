import { defineConfig } from 'vitepress'

export default defineConfig({
  lang: 'zh-CN',
  title: 'StackDeck',
  description: 'macOS 本地开发环境管理台：服务 / 站点 / 数据库 / 工具箱 / 体检看护',
  themeConfig: {
    nav: [
      { text: '指南', link: '/guide/getting-started' },
      { text: 'MCP', link: '/guide/mcp' }
    ],
    sidebar: [
      {
        text: '指南',
        items: [
          { text: '快速开始', link: '/guide/getting-started' },
          { text: '服务管理', link: '/guide/services' },
          { text: '站点', link: '/guide/sites' },
          { text: '数据库与存储', link: '/guide/data' },
          { text: '工具箱', link: '/guide/toolbox' },
          { text: '体检与看护', link: '/guide/checkup' },
          { text: 'MCP Server', link: '/guide/mcp' },
          { text: 'Windows 适配说明', link: '/guide/porting' }
        ]
      }
    ],
    outline: [2, 3],
    socialLinks: [{ icon: 'github', link: 'https://github.com/StackDeck' }]
  }
})
