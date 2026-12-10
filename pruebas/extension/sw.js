chrome.runtime.onMessage.addListener((m,s,r)=>{r({tab:s.tab&&{id:s.tab.id,url:s.tab.url,active:s.tab.active,windowId:s.tab.windowId}});return true});
