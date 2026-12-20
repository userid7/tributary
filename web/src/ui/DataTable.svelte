<script>
  // columns: [{ key, label }]. rows: objects. cell(row, column) renders custom cells. confirmRow(row) renders under the row whose `confirming` matches. detailRow(row) renders under rows whose key is in `expanded`.
  let { columns, rows, rowKey = 'id', cell = undefined, confirmRow = undefined, confirming = undefined, detailRow = undefined, expanded = undefined, label = undefined } = $props()
</script>

<div class="box">
  <table aria-label={label}>
    <thead>
      <tr>
        {#each columns as col (col.key)}
          <th scope="col">{col.label}</th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each rows as row (row[rowKey])}
        <tr>
          {#each columns as col (col.key)}
            <td data-label={col.label}>
              {#if cell}{@render cell(row, col)}{:else}{row[col.key]}{/if}
            </td>
          {/each}
        </tr>
        {#if confirmRow && confirming !== undefined && confirming === row[rowKey]}
          <tr class="confirm"><td colspan={columns.length}>{@render confirmRow(row)}</td></tr>
        {/if}
        {#if detailRow && expanded?.includes?.(row[rowKey])}
          <tr class="detail"><td colspan={columns.length}>{@render detailRow(row)}</td></tr>
        {/if}
      {/each}
    </tbody>
  </table>
</div>

<style>
  .box {
    border: 1px solid var(--line);
    border-radius: var(--r-2);
    overflow-x: auto;
    background: var(--surface);
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--t-ui);
    line-height: var(--t-ui-lh);
  }

  th {
    background: var(--sunken);
    color: var(--ink-muted);
    font-size: var(--t-small);
    font-weight: 600;
    text-align: left;
  }

  th,
  td {
    padding: var(--s-2) var(--s-3);
    vertical-align: middle;
  }

  tbody tr + tr > td,
  tbody tr:first-child > td {
    border-top: 1px solid var(--line);
  }

  tbody tr.confirm > td,
  tbody tr.detail > td {
    padding: 0;
    border-top: 0;
  }

  @media (max-width: 639px) {
    thead {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }

    table,
    tbody,
    tr,
    td {
      display: block;
    }

    tbody tr:not(.confirm) {
      border-top: 1px solid var(--line);
    }

    tbody tr:first-child {
      border-top: 0;
    }

    tbody tr > td {
      border-top: 0;
    }

    td:not([colspan])::before {
      content: attr(data-label);
      display: block;
      color: var(--ink-muted);
      font-size: var(--t-small);
      font-weight: 600;
    }
  }
</style>
