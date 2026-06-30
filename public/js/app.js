/**
 * QueryLens — frontend logic
 * Talks to the same-origin API (served by the Rust server alongside this
 * static file), so no CORS configuration is needed when used as intended.
 */

const SEVERITY_LABELS = { CRITICAL: 'Critical', WARNING: 'Warning', INFO: 'Info' };

let activeTab = 'paste';
let uploadedFile = null;

function initTabs() {
  document.querySelectorAll('.tool-tab').forEach(tab => {
    tab.addEventListener('click', () => {
      activeTab = tab.dataset.tab;
      document.querySelectorAll('.tool-tab').forEach(t => t.classList.toggle('active', t === tab));
      document.querySelectorAll('.tab-panel').forEach(p => {
        p.style.display = p.dataset.panel === activeTab ? 'block' : 'none';
      });
    });
  });
}

function initUpload() {
  const zone = document.getElementById('upload-zone');
  const input = document.getElementById('file-input');
  const filenameEl = document.getElementById('upload-filename');

  zone.addEventListener('click', () => input.click());

  input.addEventListener('change', () => {
    if (input.files.length > 0) {
      setUploadedFile(input.files[0], filenameEl);
    }
  });

  ['dragover', 'dragenter'].forEach(evt => {
    zone.addEventListener(evt, (e) => {
      e.preventDefault();
      zone.classList.add('dragover');
    });
  });
  ['dragleave', 'drop'].forEach(evt => {
    zone.addEventListener(evt, (e) => {
      e.preventDefault();
      zone.classList.remove('dragover');
    });
  });
  zone.addEventListener('drop', (e) => {
    e.preventDefault();
    if (e.dataTransfer.files.length > 0) {
      setUploadedFile(e.dataTransfer.files[0], filenameEl);
    }
  });
}

function setUploadedFile(file, filenameEl) {
  uploadedFile = file;
  filenameEl.textContent = `Selected: ${file.name}`;
  filenameEl.style.display = 'block';
}

function showError(message) {
  const banner = document.getElementById('error-banner');
  banner.textContent = message;
  banner.style.display = 'block';
  document.getElementById('results').innerHTML = '';
}

function hideError() {
  document.getElementById('error-banner').style.display = 'none';
}

async function runAnalysis() {
  hideError();
  const btn = document.getElementById('analyze-btn');
  const originalText = btn.textContent;
  btn.disabled = true;
  btn.textContent = 'Analyzing…';

  try {
    let response;

    if (activeTab === 'paste') {
      const sql = document.getElementById('sql-input').value;
      if (!sql.trim()) {
        showError('Paste a SQL query first.');
        return;
      }
      response = await fetch('/api/analyze', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ sql, source_name: 'pasted-query' })
      });
    } else {
      if (!uploadedFile) {
        showError('Choose a .sql file to upload first.');
        return;
      }
      const formData = new FormData();
      formData.append('file', uploadedFile);
      response = await fetch('/api/analyze/file', {
        method: 'POST',
        body: formData
      });
    }

    if (!response.ok) {
      let message = `Request failed (${response.status})`;
      try {
        const errBody = await response.json();
        if (errBody.error) message = errBody.error;
      } catch (e) { /* response wasn't JSON */ }
      showError(message);
      return;
    }

    const report = await response.json();
    renderResults(report);
  } catch (err) {
    showError(`Could not reach the QueryLens API. Is the server running? (${err.message})`);
  } finally {
    btn.disabled = false;
    btn.textContent = originalText;
  }
}

function renderResults(report) {
  const resultsEl = document.getElementById('results');

  if (!report.queries || report.queries.length === 0) {
    resultsEl.innerHTML = `<div class="empty-state">No SQL statements found to analyze.</div>`;
    return;
  }

  const totalFindings = report.queries.reduce((sum, q) => sum + q.findings.length, 0);
  const criticalCount = countBySeverity(report, 'CRITICAL');
  const warningCount = countBySeverity(report, 'WARNING');
  const infoCount = countBySeverity(report, 'INFO');

  let summaryHtml = `<div class="results-summary">
    <strong>${report.queries.length}</strong> quer${report.queries.length === 1 ? 'y' : 'ies'} analyzed`;

  if (totalFindings === 0) {
    summaryHtml += `<span class="pill clean">✓ No issues found</span>`;
  } else {
    if (criticalCount > 0) summaryHtml += `<span class="pill critical">${criticalCount} critical</span>`;
    if (warningCount > 0) summaryHtml += `<span class="pill warning">${warningCount} warning</span>`;
    if (infoCount > 0) summaryHtml += `<span class="pill info">${infoCount} info</span>`;
  }
  summaryHtml += `</div>`;

  const queryBlocks = report.queries.map((q, i) => renderQueryBlock(q, i)).join('');

  resultsEl.innerHTML = summaryHtml + queryBlocks;
}

function countBySeverity(report, severity) {
  return report.queries.reduce(
    (sum, q) => sum + q.findings.filter(f => f.severity === severity).length,
    0
  );
}

function renderQueryBlock(query, index) {
  const head = `<div class="query-block-head"><span>Query #${index + 1}</span></div>`;
  const sqlDisplay = `<div class="query-sql">${escapeHtml(truncateForDisplay(query.sql))}</div>`;

  if (query.parse_error) {
    return `<div class="query-block">${head}${sqlDisplay}
      <div class="parse-error">Could not parse this statement: ${escapeHtml(query.parse_error)}</div>
    </div>`;
  }

  if (query.findings.length === 0) {
    return `<div class="query-block">${head}${sqlDisplay}
      <div class="query-clean">✓ No issues found.</div>
    </div>`;
  }

  const findingsHtml = query.findings.map(f => `
    <div class="finding">
      <div class="finding-marker ${f.severity.toLowerCase()}"></div>
      <div class="finding-body">
        <span class="finding-tag ${f.severity.toLowerCase()}">${SEVERITY_LABELS[f.severity] || f.severity} · ${escapeHtml(f.rule_id)}</span>
        <div class="finding-message">${escapeHtml(f.message)}</div>
        <div class="finding-suggestion">${escapeHtml(f.suggestion)}</div>
      </div>
    </div>
  `).join('');

  return `<div class="query-block">${head}${sqlDisplay}${findingsHtml}</div>`;
}

function truncateForDisplay(sql, maxLen = 400) {
  const collapsed = sql.trim();
  if (collapsed.length > maxLen) {
    return collapsed.slice(0, maxLen) + '…';
  }
  return collapsed;
}

function escapeHtml(str) {
  const div = document.createElement('div');
  div.textContent = str;
  return div.innerHTML;
}

document.addEventListener('DOMContentLoaded', () => {
  initTabs();
  initUpload();
  document.getElementById('analyze-btn').addEventListener('click', runAnalysis);

  // Allow Cmd/Ctrl+Enter in the textarea to trigger analysis, since that's
  // the natural muscle-memory shortcut for "run this".
  document.getElementById('sql-input').addEventListener('keydown', (e) => {
    if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
      runAnalysis();
    }
  });
});
