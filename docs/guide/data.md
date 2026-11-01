# 数据库与存储

## 关系型（只读浏览）

MySQL / MariaDB / PostgreSQL：库 → 表 → 行分页，表结构查看，SQL 查询（只读白名单）+ 查询历史（20 条）。

连接串快捷复制（密码占位 `<password>`）。

## Redis

键扫描（模式过滤）、类型徽章、TTL 管理、值查看/复制。

## MongoDB（需本机 mongosh）

库 → 集合 → 文档分页 + 计数（只读）。

## SQLite

直接打开 .db 文件浏览与只读查询。

## S3 对象存储（MinIO / RustFS）

桶列表 → 对象键分页（前缀过滤）→ 预签名 URL 一键复制（1 小时）。SigV4 手写签名，零依赖。
