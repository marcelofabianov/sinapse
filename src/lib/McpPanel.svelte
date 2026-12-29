<script lang="ts">
  import { MCP_STATES, serverName } from './labels';
  import type { McpStatus, Session } from './types';

  let { sessions }: { sessions: Session[] } = $props();

  // Worst first: a server that failed in one session matters more than its successes.
  const SEVERITY: McpStatus[] = ['failed', 'connecting', 'closed', 'connected'];

  interface Row {
    name: string;
    calls: number;
    statuses: Record<McpStatus, number>;
  }
  const rows = $derived.by(() => {
    const byName: Record<string, Row> = {};
    for (const server of sessions.flatMap((session) => session.mcp ?? [])) {
      const row = (byName[server.name] ??= {
        name: server.name,
        calls: 0,
        statuses: { connected: 0, connecting: 0, failed: 0, closed: 0 },
      });
      row.calls += server.calls;
      row.statuses[server.status] += 1;
    }
    const worst = (row: Row) => SEVERITY.findIndex((status) => row.statuses[status] > 0);
    return Object.values(byName).sort(
      (a, b) => worst(a) - worst(b) || b.calls - a.calls || a.name.localeCompare(b.name),
    );
  });
</script>

{#if rows.length > 0}
  <section class="card">
    <h2>Servidores MCP do Claude</h2>
    <table>
      <thead>
        <tr><th>Servidor</th><th>Estado nas sessões abertas</th><th>Chamadas</th></tr>
      </thead>
      <tbody>
        {#each rows as row (row.name)}
          <tr>
            <td title={row.name}>{serverName(row.name)}</td>
            <td>
              {#each SEVERITY.filter((status) => row.statuses[status] > 0) as status (status)}
                <span>
                  <em style:color={MCP_STATES[status].color}>{MCP_STATES[status].icon}</em>
                  {MCP_STATES[status].label} em {row.statuses[status]}
                </span>
              {/each}
            </td>
            <td>{row.calls}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </section>
{/if}

<style>
  h2 {
    font-size: 15px;
    font-weight: 600;
    margin-bottom: 8px;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }
  th {
    font-size: 12px;
    font-weight: 500;
    color: var(--ink-2);
    text-align: left;
  }
  th,
  td {
    padding: 7px 0;
    border-bottom: 1px solid var(--hairline);
  }
  tr:last-child td {
    border-bottom: none;
  }
  th:last-child,
  td:last-child {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  span {
    margin-right: 16px;
    white-space: nowrap;
  }
  em {
    font-style: normal;
  }
</style>
