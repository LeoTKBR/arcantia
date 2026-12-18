/* Progressive enhancement. All content, downloads and navigation work without JavaScript. */
(() => {
  "use strict";
  const pt = document.documentElement.lang.toLowerCase().startsWith("pt");
  const words = pt ? {
    copy:"Copiar", copied:"Copiado!", copyFailed:"Não foi possível copiar. Selecione o texto manualmente.",
    expand:"Abrir menu", collapse:"Fechar menu", results:(n)=>n===1?"1 resultado":n+" resultados"
  } : {
    copy:"Copy", copied:"Copied!", copyFailed:"Could not copy. Select the text manually.",
    expand:"Open menu", collapse:"Close menu", results:(n)=>n===1?"1 result":n+" results"
  };
  const status = document.querySelector("[data-status]");
  const announce = (message) => { if(status) status.textContent=message; };
  const header = document.querySelector(".header");
  const menu = document.querySelector(".menu-toggle");
  const nav = document.querySelector("#site-nav");
  if (menu && nav && header) {
    function setMenu(open) {
      menu.setAttribute("aria-expanded", String(open));
      menu.setAttribute("aria-label", open ? words.collapse : words.expand);
      nav.classList.toggle("menu-open", open);
    }
    menu.hidden=false;
    document.documentElement.classList.add("enhanced");
    setMenu(false);
    menu.addEventListener("click",()=>setMenu(menu.getAttribute("aria-expanded")!=="true"));
    nav.addEventListener("click",(event)=>{if(event.target.closest("a"))setMenu(false);});
    document.addEventListener("click",(event)=>{if(!header.contains(event.target))setMenu(false);});
    document.addEventListener("keydown",(event)=>{if(event.key==="Escape"&&menu.getAttribute("aria-expanded")==="true"){setMenu(false);menu.focus();}});
    const desktop = window.matchMedia("(min-width: 791px)");
    if(desktop.addEventListener)desktop.addEventListener("change",()=>setMenu(false));
  }

  async function copyText(value) {
    if (navigator.clipboard && window.isSecureContext) {
      try { await navigator.clipboard.writeText(value); return true; } catch (_) { /* fallback */ }
    }
    const previous = document.activeElement;
    const textarea = document.createElement("textarea");
    textarea.value=value;
    textarea.setAttribute("readonly","");
    textarea.style.cssText="position:fixed;left:-9999px;top:0;opacity:0;";
    document.body.append(textarea);
    textarea.select();
    let ok=false;
    try { ok=document.execCommand("copy"); } catch (_) { /* unsupported */ }
    textarea.remove();
    if(previous && typeof previous.focus==="function")previous.focus();
    return ok;
  }
  function addCopyButton(container,target) {
    const button=document.createElement("button");
    button.type="button";
    button.className="copy-btn";
    button.textContent=words.copy;
    button.setAttribute("aria-label",words.copy+" "+(target.classList.contains("digest")?"SHA-256":pt?"comandos":"commands"));
    let timeout;
    button.addEventListener("click",async()=>{
      const ok=await copyText(target.textContent.trim());
      window.clearTimeout(timeout);
      if(ok){button.textContent=words.copied;button.dataset.copied="true";announce(words.copied);}
      else {announce(words.copyFailed);button.textContent=pt?"Falhou":"Failed";}
      timeout=window.setTimeout(()=>{button.textContent=words.copy;delete button.dataset.copied;},2200);
    });
    container.append(button);
  }
  document.querySelectorAll(".digest-wrap").forEach((container)=>{const target=container.querySelector(".digest");if(target)addCopyButton(container,target);});
  document.querySelectorAll(".content-block pre").forEach((pre)=>{
    const wrapper=document.createElement("div");
    wrapper.className="code-block";
    pre.before(wrapper);
    wrapper.append(pre);
    addCopyButton(wrapper,pre.querySelector("code")||pre);
  });

  const normalize=(v)=>v.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g,"").trim();
  const match=(value,query)=>query.split(/\s+/).every((token)=>normalize(value).includes(token));
  document.querySelectorAll("[data-search-module]").forEach((module)=>{
    const input=module.querySelector("[data-search-input]");
    const clear=module.querySelector("[data-search-clear]");
    const count=module.querySelector("[data-search-count]");
    const empty=module.querySelector("[data-search-empty]");
    const toolbar=module.querySelector("[data-search-tools]");
    if(!input||!count||!empty||!toolbar)return;
    const mode=module.dataset.searchModule;
    const details=Array.from(module.querySelectorAll("details.faq"));
    const groups=Array.from(module.querySelectorAll("[data-doc-group]"));
    let previousOpen=null;
    function update(){
      const q=normalize(input.value);
      let visible=0;
      if(mode==="faq"){
        if(q && previousOpen===null)previousOpen=details.map((d)=>d.open);
        details.forEach((detail,index)=>{
          const ok=!q||match(detail.textContent,q);
          detail.hidden=!ok;
          if(ok){visible++;if(q)detail.open=true;else if(previousOpen!==null)detail.open=previousOpen[index];}
          if(!q && previousOpen!==null)detail.open=previousOpen[index];
        });
        if(!q)previousOpen=null;
      }else{
        groups.forEach((group)=>{
          const heading=group.querySelector("h3")?.textContent||"";
          let found=0;
          group.querySelectorAll(".source-list a").forEach((link)=>{
            const ok=!q||match(heading+" "+link.textContent,q);
            link.hidden=!ok;
            if(ok){found++;visible++;}
          });
          group.hidden=found===0;
        });
      }
      count.textContent=words.results(visible);
      empty.hidden=visible!==0;
      if(clear)clear.disabled=!input.value;
    }
    toolbar.hidden=false;
    input.addEventListener("input",update);
    if(clear)clear.addEventListener("click",()=>{input.value="";update();input.focus();});
    input.addEventListener("keydown",(e)=>{if(e.key==="Escape"){input.value="";update();}});
    update();
  });
  const links=Array.from(document.querySelectorAll(".aside a[href^='#']"));
  const sections=links.map((a)=>document.getElementById(a.hash.slice(1)));
  const topButton=document.querySelector(".to-top");
  let ticking=false;
  function updateScroll(){
    ticking=false;
    if(topButton)topButton.hidden=window.scrollY<480;
    if(links.length){
      const offset=(header?.getBoundingClientRect().height||70)+74;
      let active=0;
      sections.forEach((section,index)=>{if(section && section.getBoundingClientRect().top<=offset)active=index;});
      links.forEach((a,index)=>index===active?a.setAttribute("aria-current","location"):a.removeAttribute("aria-current"));
    }
  }
  function onScroll(){if(!ticking){ticking=true;window.requestAnimationFrame(updateScroll);}}
  window.addEventListener("scroll",onScroll,{passive:true});
  window.addEventListener("resize",onScroll,{passive:true});
  updateScroll();
})();
