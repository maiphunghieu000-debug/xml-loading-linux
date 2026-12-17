import React, { useState } from 'react';
import { Code2, FileSpreadsheet, Menu, Package, X } from 'lucide-react';
import { XmlWorkbench } from './components/XmlWorkbench';
import { RustCodeExplorer } from './components/RustCodeExplorer';
import { AppImagePipeline } from './components/AppImagePipeline';

type SectionId = 'workbench' | 'rust-code' | 'appimage';

const NAV_ITEMS: ReadonlyArray<{
  id: SectionId;
  label: string;
  breadcrumb: string;
  icon: React.ComponentType<{ className?: string }>;
}> = [
  {
    id: 'workbench',
    label: 'Bóc tách XML (TT78)',
    breadcrumb: 'XMLInvoiceParser / Bóc tách XML (TT78)',
    icon: FileSpreadsheet,
  },
  {
    id: 'rust-code',
    label: 'Mã nguồn Rust Linux',
    breadcrumb: 'XMLInvoiceParser / Mã nguồn Rust Native Linux',
    icon: Code2,
  },
  {
    id: 'appimage',
    label: 'Đóng gói AppImage',
    breadcrumb: 'XMLInvoiceParser / Đóng gói AppImage & GitHub',
    icon: Package,
  },
];

export default function App() {
  const [section, setSection] = useState<SectionId>('workbench');
  const [mobileNavOpen, setMobileNavOpen] = useState(false);

  const currentNav = NAV_ITEMS.find((n) => n.id === section) ?? NAV_ITEMS[0];

  const handleSelectSection = (id: SectionId) => {
    setSection(id);
    setMobileNavOpen(false);
  };

  return (
    <div className="flex min-h-screen bg-slate-50 text-slate-900">
      {/* Desktop Left Sidebar */}
      <aside className="hidden w-64 shrink-0 flex-col border-r border-slate-200 bg-white lg:flex">
        <div className="flex h-14 items-center border-b border-slate-200 px-5">
          <span className="text-base font-bold tracking-tight text-slate-900 whitespace-nowrap">
            XMLInvoiceParser
          </span>
        </div>

        <nav className="flex-1 space-y-1 p-3" aria-label="Điều hướng chính">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const active = section === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => handleSelectSection(item.id)}
                className={`flex w-full items-center gap-2.5 rounded-md px-3 py-2 text-sm font-medium transition-colors whitespace-nowrap ${
                  active
                    ? 'bg-teal-50 text-teal-800'
                    : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900'
                }`}
              >
                <Icon className="h-4 w-4 shrink-0" />
                <span>{item.label}</span>
              </button>
            );
          })}
        </nav>

        <div className="border-t border-slate-200 p-4 text-xs text-slate-500 space-y-1">
          <div className="font-medium text-slate-700">Nguồn đã clone</div>
          <div className="font-mono text-[11px] break-all text-slate-600">
            maiphunghieu000-debug/Xml-loading
          </div>
          <div>Linux x86_64 · Rust eframe/egui</div>
        </div>
      </aside>

      {/* Mobile Drawer */}
      {mobileNavOpen && (
        <div className="fixed inset-0 z-50 flex lg:hidden">
          <div
            className="fixed inset-0 bg-slate-900/40"
            onClick={() => setMobileNavOpen(false)}
          />
          <aside className="relative flex w-64 flex-col bg-white shadow-xl">
            <div className="flex h-14 items-center justify-between border-b border-slate-200 px-4">
              <span className="text-base font-bold text-slate-900">XMLInvoiceParser</span>
              <button
                type="button"
                onClick={() => setMobileNavOpen(false)}
                aria-label="Đóng menu"
                className="rounded-md p-1.5 text-slate-500 hover:bg-slate-100"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <nav className="space-y-1 p-3" aria-label="Điều hướng di động">
              {NAV_ITEMS.map((item) => {
                const Icon = item.icon;
                const active = section === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => handleSelectSection(item.id)}
                    className={`flex w-full items-center gap-2.5 rounded-md px-3 py-2.5 text-sm font-medium ${
                      active
                        ? 'bg-teal-50 text-teal-800'
                        : 'text-slate-600 hover:bg-slate-100'
                    }`}
                  >
                    <Icon className="h-4 w-4 shrink-0" />
                    <span>{item.label}</span>
                  </button>
                );
              })}
            </nav>
          </aside>
        </div>
      )}

      {/* Main Column */}
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-14 items-center justify-between gap-4 border-b border-slate-200 bg-white px-4 lg:px-6">
          <div className="flex min-w-0 items-center gap-3">
            <button
              type="button"
              onClick={() => setMobileNavOpen(true)}
              aria-label="Mở menu điều hướng"
              className="rounded-md p-1.5 text-slate-600 hover:bg-slate-100 lg:hidden"
            >
              <Menu className="h-5 w-5" />
            </button>
            <div className="truncate text-sm font-medium text-slate-600">
              {currentNav.breadcrumb}
            </div>
          </div>

          <button
            type="button"
            onClick={() => setSection(section === 'appimage' ? 'workbench' : 'appimage')}
            className="rounded-md bg-slate-900 px-3.5 py-2 text-xs font-medium text-white transition-colors hover:bg-slate-800 whitespace-nowrap shrink-0"
          >
            {section === 'appimage' ? 'Mở trình bóc tách XML' : 'Xem quy trình AppImage'}
          </button>
        </header>

        <main className="flex-1 p-4 lg:p-6">
          <div className="mx-auto max-w-7xl">
            {section === 'workbench' && <XmlWorkbench />}
            {section === 'rust-code' && <RustCodeExplorer />}
            {section === 'appimage' && <AppImagePipeline />}
          </div>
        </main>
      </div>
    </div>
  );
}
