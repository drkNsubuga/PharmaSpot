-- The currency is its official three-letter code (ISO 4217). Shops from before have a sign such as "USh".
UPDATE setting SET value = json_set(value, '$.currency', coalesce((SELECT substr(pair, 4) FROM (
  WITH RECURSIVE part(pair, rest) AS (
    SELECT NULL, 'UG UGX,KE KES,TZ TZS,RW RWF,AE AED,BD BDT,BI BIF,BW BWP,CD CDF,CI XOF,CM XAF,DZ DZD,EG EGP,ET ETB,GB GBP,GH GHS,ID IDR,IN INR,IQ IQD,JO JOD,KW KWD,LK LKR,LR LRD,LY LYD,MA MAD,MG MGA,MW MWK,MY MYR,MZ MZN,NA NAD,NG NGN,NP NPR,PH PHP,PK PKR,SA SAR,SD SDG,SL SLE,SN XOF,SO SOS,SS SSP,TN TND,US USD,YE YER,ZA ZAR,ZM ZMW,ZW USD,'
    UNION ALL SELECT substr(rest, 1, 6), substr(rest, 8) FROM part WHERE rest <> '')
  SELECT pair FROM part) WHERE substr(pair, 1, 2) = json_extract(value, '$.country')), 'USD'))
WHERE key = 'shop' AND json_extract(value, '$.currency') NOT GLOB '[A-Z][A-Z][A-Z]';
