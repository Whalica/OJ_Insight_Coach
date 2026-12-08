# 无凭据训练快照 v1

Coach 按成员导入 UTF-8 JSON。先在成员档案绑定平台和账号，再选择对应文件。平台和账号字段必须与当前绑定一致。平台可填 Codeforces、AtCoder、洛谷、牛客、QOJ 或 LeetCode。文件只接收下述已定义字段。

```json
{
  "schema_version": 1,
  "platform": "QOJ",
  "handle": "sample-user",
  "collected_at": "2026-12-01T13:00:00+08:00",
  "starts_on": "2026-11-25",
  "ends_on": "2026-12-01",
  "coverage": "部分",
  "note": "选手在本机导出",
  "problems": [
    {
      "problem_id": "1234",
      "title": "Example",
      "day": "2026-12-01"
    }
  ]
}
```

- 采集时间使用带偏移或 Z 的 RFC 3339 时间。同账号同采集时刻重复导入时只保留已有快照。
- 覆盖可填「逐题」「部分」「汇总」「未知」。只有来源确实覆盖所申报区间，才填写「逐题」。未知区间或日期可用 JSON null。
- 题目数组可以为空。同一快照按平台原始题目标识去重。记录表达采集时可观察到的通过题目及日期。
- 公开同步也使用此结构，当前 Codeforces 公开 API 和 AtCoder Problems 都保守标记为「部分」。
