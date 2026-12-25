<script>
  // columns: [{ key, label, actions? }]. `actions: true` puts that cell at the end of the title line under 640 px. rows: objects. cell(row, column) renders custom cells. confirmRow(row) renders under the row whose `confirming` matches. detailRow(row) renders under rows whose key is in `expanded`.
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
            <td data-label={col.label} data-actions={col.actions ? 'true' : undefined}>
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
    padding: var(--row-pad-y) var(--row-pad-x);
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

    /* Each row is a short block (DESIGN 5.17): the first cell is the title line with the actions cell at its
       end, every other cell with a value one label and value line. */
    tbody tr:not(.confirm, .detail) {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: var(--s-1) var(--s-2);
      padding: var(--panel-pad);
      border-top: 1px solid var(--line);
    }

    tbody tr:first-child:not(.confirm, .detail) {
      border-top: 0;
    }

    tbody tr > td {
      border-top: 0;
    }

    tbody tr > td:not([colspan]) {
      position: relative;
      border-top: 0;
      order: 2;
      flex: 0 0 100%;
      min-width: 0;
      padding: 0 0 0 calc(var(--field-label-w) + var(--s-2));
      overflow-wrap: anywhere;
    }

    td:not([colspan])::before {
      content: attr(data-label);
      position: absolute;
      top: 0;
      left: 0;
      width: var(--field-label-w);
      color: var(--ink-muted);
      font-size: var(--t-small);
    }

    tbody tr > td:not([colspan]):first-child {
      order: 0;
      flex: 1 1 var(--field-label-w);
      padding-left: 0;
      font-weight: 600;
    }

    tbody tr > td[data-actions]:not([colspan]) {
      order: 1;
      flex: 0 1 auto;
      margin-left: auto;
      padding-left: 0;
      text-align: right;
    }

    td:first-child:not([colspan])::before,
    td[data-actions]::before {
      content: none;
    }

    /* Empty cells are left out; a hidden "none" stays for screen readers only (DESIGN 5.20). */
    tbody tr > td:empty {
      display: none;
    }

    tbody tr > td:has(> :global(.sr-only:only-child)) {
      position: absolute;
      width: 1px;
      height: 1px;
      overflow: hidden;
      clip-path: inset(50%);
    }
  }
</style>
