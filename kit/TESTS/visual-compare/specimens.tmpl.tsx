import { useState } from "react";
import { Plus, Printer, Search } from "lucide-react";
import { Button } from "@@UI@@/button";
import { Input, Field, Textarea } from "@@UI@@/input";
import { Select } from "@@UI@@/select";
import { Switch, Checkbox, Segmented, Slider } from "@@UI@@/toggles";
import { Badge, Dot } from "@@UI@@/badge";
import { Card, CardHeader, CardBody, PageHeader } from "@@UI@@/card";
import { Dialog } from "@@UI@@/dialog";
import { Stepper, Row } from "@@STEPPER@@";

function Section({ name, children }: { name: string; children: React.ReactNode }) {
  return <section data-spec={name} style={{ padding: 16, background: "var(--surface)", width: 760 }}>{children}</section>;
}

function Specimens() {
  const [sw, setSw] = useState(true);
  const [cb, setCb] = useState(true);
  const [seg, setSeg] = useState("b");
  const [sel, setSel] = useState<string | null>("b");
  const [val, setVal] = useState(3);
  const [sl, setSl] = useState(40);
  const opts = [{ value: "a", label: "أ" }, { value: "b", label: "ب" }, { value: "c", label: "ج" }];
  return (
    <div>
      <Section name="buttons">
        {(["primary", "secondary", "ghost", "subtle", "danger"] as const).map((v) => (
          <div key={v} style={{ display: "flex", gap: 8, alignItems: "center", marginBottom: 8 }}>
            <Button variant={v} size="sm">sm {v}</Button>
            <Button variant={v}>md {v}</Button>
            <Button variant={v} size="lg">lg {v}</Button>
            <Button variant={v} size="icon" aria-label="x"><Plus /></Button>
            <Button variant={v} disabled>off</Button>
          </div>
        ))}
        <Button variant="primary"><Printer />طباعة</Button>
      </Section>
      <Section name="inputs">
        <Field label="الاسم" hint="تلميح"><Input placeholder="اكتب" /></Field>
        <div style={{ height: 8 }} />
        <Input icon={<Search />} placeholder="بحث" />
        <div style={{ height: 8 }} />
        <Textarea rows={2} defaultValue="نص" />
      </Section>
      <Section name="controls">
        <Select value={sel} onChange={setSel} options={opts} aria-label="اختيار" />
        <div style={{ height: 12 }} />
        <Switch checked={sw} onChange={setSw} label="تشغيل" />
        <div style={{ height: 8 }} />
        <Checkbox checked={cb} onChange={setCb} label="خانة" />
        <div style={{ height: 12 }} />
        <Segmented value={seg} onChange={setSeg} options={opts} />
        <div style={{ height: 12 }} />
        <Slider value={sl} onChange={setSl} min={0} max={100} aria-label="شريط" />
        <div style={{ height: 12 }} />
        <Row label="النسخ"><Stepper value={val} onChange={setVal} min={1} max={9} ariaLabel="عدد النسخ" /></Row>
      </Section>
      <Section name="badges">
        {(["neutral", "accent", "danger", "warning", "success"] as const).map((t) => (
          <Badge key={t} tone={t} style={{ marginInlineEnd: 6 }}>{t}</Badge>
        ))}
        <div style={{ marginTop: 8 }}><Dot color="#2e7d57" /> <Dot color="#b42318" /></div>
      </Section>
      <Section name="cards">
        <Card>
          <CardHeader title="عنوان" description="وصف" actions={<Button size="sm">إجراء</Button>} />
          <CardBody>محتوى البطاقة</CardBody>
        </Card>
        <div style={{ height: 12 }} />
        <PageHeader title="الصفحة" subtitle="وصف الصفحة" actions={<Button variant="primary">حفظ</Button>} />
      </Section>
      <Section name="dialog">
        <div style={{ position: "relative", height: 260 }}>
          <Dialog open onClose={() => {}} title="عنوان الحوار" footer={<Button variant="primary">حفظ</Button>}>
            <p>نص داخل الحوار</p>
          </Dialog>
        </div>
      </Section>
    </div>
  );
}

export default Specimens;
